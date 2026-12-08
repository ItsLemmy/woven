use std::io::Write;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;

pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const MOST_RUNNING: usize = 4;
pub const MOST_COMMAND: usize = 2000;
pub const ENV_EVENT: &str = "WOVEN_EVENT";
pub const ENV_AGENT: &str = "WOVEN_AGENT";
pub const ENV_TITLE: &str = "WOVEN_TITLE";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Event {
    #[default]
    TaskEnded,
    AgentAsked,
    TabHanded,
}

impl Event {
    pub const ALL: [Event; 3] = [Event::TaskEnded, Event::AgentAsked, Event::TabHanded];

    pub fn id(self) -> &'static str {
        match self {
            Event::TaskEnded => "task_ended",
            Event::AgentAsked => "agent_asked",
            Event::TabHanded => "tab_handed",
        }
    }

    pub fn from_id(id: &str) -> Option<Event> {
        Event::ALL.into_iter().find(|event| event.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Event::TaskEnded => "A thread ends",
            Event::AgentAsked => "An agent asks you",
            Event::TabHanded => "An agent hands you a tab",
        }
    }

    pub fn next(self) -> Event {
        let at = Event::ALL
            .iter()
            .position(|each| *each == self)
            .unwrap_or(0);
        Event::ALL[(at + 1) % Event::ALL.len()]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    pub event: Event,
    pub agent: String,
    pub title: String,
}

impl Payload {
    pub fn env(&self) -> [(&'static str, String); 3] {
        [
            (ENV_EVENT, self.event.id().to_string()),
            (ENV_AGENT, self.agent.clone()),
            (ENV_TITLE, self.title.clone()),
        ]
    }

    pub fn json(&self) -> String {
        json!({ "event": self.event.id(), "agent": self.agent, "title": self.title }).to_string()
    }
}

pub fn command_of(typed: &str) -> Option<String> {
    let command = typed.trim();
    (!command.is_empty() && command.len() <= MOST_COMMAND && !command.contains('\0'))
        .then(|| command.to_string())
}

fn shell(command: &str) -> Command {
    #[cfg(unix)]
    let mut shell = crate::child::command("/bin/sh");
    #[cfg(unix)]
    shell.arg("-c").arg(command);
    #[cfg(not(unix))]
    let mut shell = crate::child::command("cmd");
    #[cfg(not(unix))]
    shell.arg("/C").arg(command);
    shell
}

pub fn run(command: &str, payload: &Payload, timeout: Duration) -> Result<(), String> {
    let mut shell = shell(command);
    shell
        .envs(payload.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut shell, 0);
    let mut child = shell.spawn().map_err(|_| "it couldn't start".to_string())?;
    let input = payload.json();
    if let Some(mut stdin) = child.stdin.take() {
        std::thread::spawn(move || _ = stdin.write_all(input.as_bytes()));
    }
    match waited(child, timeout) {
        Ok(Some(status)) if status.success() => Ok(()),
        Ok(Some(status)) => Err(match status.code() {
            Some(code) => format!("it exited with {code}"),
            None => "it was stopped".to_string(),
        }),
        Ok(None) => Err(format!("it ran over {} s", timeout.as_secs())),
        Err(_) => Err("it couldn't be waited on".to_string()),
    }
}

#[cfg(unix)]
fn waited(mut child: Child, timeout: Duration) -> std::io::Result<Option<ExitStatus>> {
    let pid = child.id();
    let (exited, heard) = mpsc::channel();
    std::thread::spawn(move || {
        exit_seen(pid);
        _ = exited.send(());
    });
    let timed_out = heard.recv_timeout(timeout).is_err();
    if timed_out {
        // SAFETY: kill takes no pointer; the group is the child's own, which isn't reaped yet.
        unsafe {
            libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
        }
        _ = child.kill();
    }
    let status = child.wait()?;
    Ok((!timed_out).then_some(status))
}

#[cfg(unix)]
fn exit_seen(pid: u32) {
    // SAFETY: waitid writes only `info`; WNOWAIT leaves the child unreaped, so its pid stays ours.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let flags = libc::WEXITED | libc::WNOWAIT;
    loop {
        let found = unsafe { libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, flags) };
        if found == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return;
        }
    }
}

#[cfg(not(unix))]
fn waited(mut child: Child, timeout: Duration) -> std::io::Result<Option<ExitStatus>> {
    let pid = child.id();
    let (done, heard) = mpsc::channel();
    std::thread::spawn(move || _ = done.send(child.wait()));
    match heard.recv_timeout(timeout) {
        Ok(status) => status.map(Some),
        Err(_) => {
            crate::sign_in::end_process(pid);
            Ok(None)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    fn payload() -> Payload {
        Payload {
            event: Event::AgentAsked,
            agent: "Claude Code".into(),
            title: "Book a table for two; $(rm -rf ~)".into(),
        }
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("woven-hooks-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn each_event_has_its_own_id_and_cycles_through_all() {
        for event in Event::ALL {
            assert_eq!(Event::from_id(event.id()), Some(event));
        }
        assert_eq!(Event::from_id("tab_loaded"), None);
        let mut seen = vec![Event::default()];
        while seen.len() < 4 {
            seen.push(seen.last().unwrap().next());
        }
        assert_eq!(
            seen,
            [
                Event::TaskEnded,
                Event::AgentAsked,
                Event::TabHanded,
                Event::TaskEnded
            ]
        );
    }

    #[test]
    fn a_payload_holds_the_event_the_agent_and_the_title_only() {
        let payload = payload();
        let names: Vec<&str> = payload.env().iter().map(|(name, _)| *name).collect();
        assert_eq!(names, [ENV_EVENT, ENV_AGENT, ENV_TITLE]);
        let json: serde_json::Value = serde_json::from_str(&payload.json()).unwrap();
        let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["event", "agent", "title"]);
        assert_eq!(json["event"], "agent_asked");
    }

    #[test]
    fn a_command_is_trimmed_and_never_empty_or_huge() {
        assert_eq!(command_of("  say hi \n"), Some("say hi".into()));
        assert_eq!(command_of("   "), None);
        assert_eq!(command_of(&"x".repeat(MOST_COMMAND + 1)), None);
        assert_eq!(command_of("a\0b"), None);
    }

    #[test]
    fn a_hook_reads_its_payload_from_the_environment_and_stdin() {
        let folder = folder("payload");
        let env = folder.join("env");
        let stdin = folder.join("stdin");
        let command = format!(
            "printf '%s|%s|%s' \"$WOVEN_EVENT\" \"$WOVEN_AGENT\" \"$WOVEN_TITLE\" > '{}'; cat > '{}'",
            env.display(),
            stdin.display()
        );
        assert_eq!(run(&command, &payload(), TIMEOUT), Ok(()));
        assert_eq!(
            std::fs::read_to_string(&env).unwrap(),
            "agent_asked|Claude Code|Book a table for two; $(rm -rf ~)"
        );
        assert_eq!(std::fs::read_to_string(&stdin).unwrap(), payload().json());
        _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failing_hook_says_how() {
        assert_eq!(
            run("exit 3", &payload(), TIMEOUT),
            Err("it exited with 3".into())
        );
        assert_eq!(run("true", &payload(), TIMEOUT), Ok(()));
    }

    #[test]
    fn a_hanging_hook_is_stopped_at_its_time_with_its_children() {
        let folder = folder("hang");
        let late = folder.join("late");
        let command = format!("(sleep 2; touch '{}') & sleep 30", late.display());
        let began = Instant::now();
        let ran = run(&command, &payload(), Duration::from_secs(1));
        assert_eq!(ran, Err("it ran over 1 s".into()));
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "{:?}",
            began.elapsed()
        );
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!late.exists(), "a child of the hook outlived it");
        _ = std::fs::remove_dir_all(&folder);
    }
}
