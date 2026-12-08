use std::io::Write;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

use super::*;

fn next(heard: &mut UnboundedReceiver<Heard>) -> Option<Heard> {
    futures::executor::block_on(heard.next())
}

#[test]
fn said_keeps_plain_words_and_drops_what_a_sign_in_carries() {
    assert_eq!(
        said("  Error: couldn't reach the sign-in service\r"),
        Some("Error: couldn't reach the sign-in service".into())
    );
    assert_eq!(
        said("Open https://auth.example.test/cb?code=made-up to finish"),
        None
    );
    assert_eq!(said("Go to www.example.test/device"), None);
    assert_eq!(
        said("Saved eyJhbGciOiJub25lIn0.eyJzdWIiOiJtYWRlLXVwIn0.c2ln"),
        None
    );
    assert_eq!(said("Paste this code where asked: K7Q2-9XZ4"), None);
    assert_eq!(said("Enter ABC123 to continue"), None);
    assert_eq!(
        said("Exited with status 1"),
        Some("Exited with status 1".into())
    );
    assert_eq!(said("   "), None);
    assert_eq!(
        said(&format!(
            "Couldn't log in: Couldn't save your login. Claude Code can't write to \
             /Users/someone/Library/Application Support/{}/Assistants/Claude (EPERM). Make \
             sure it's a folder you own and can write to, then log in again.",
            crate::PRODUCT
        )),
        Some("Couldn't log in: Couldn't save your login.".into())
    );
    assert_eq!(
        said("Signed in. Enter ABC123 to continue. Then come back."),
        Some("Signed in.".into())
    );
    let long = "the sign-in didn't finish ".repeat(10);
    let kept = said(&long).unwrap();
    assert!(kept.ends_with('…') && kept.chars().count() <= 161);
}

#[test]
#[should_panic(expected = "a test may start only a stand-in")]
fn a_test_cant_start_a_program_outside_its_folder() {
    let (heard, _) = unbounded();
    let program = std::env::current_dir().unwrap().join("claude");
    _ = start(Cli::Claude, &program, None, Runs::Unboxed, heard);
}

#[test]
fn a_tab_is_quiet_while_it_shows_a_sign_in() {
    set_quiet(77_001, Some(sign_in_title(Cli::Claude)));
    assert!(quiet(77_001) && !quiet(77_002));
    assert_eq!(quiet_title(77_001).as_deref(), Some("Sign in to Claude"));
    assert_eq!(quiet_title(77_002), None);
    set_quiet(77_001, None);
    assert!(!quiet(77_001));
    assert_eq!(quiet_title(77_001), None);
}

#[cfg(unix)]
mod claude {
    use std::path::PathBuf;
    use std::process::Stdio;

    use super::*;

    fn stand_in(name: &str, script: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("ilo-sign-in-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("claude");
        let mut writer = crate::child::command("/bin/sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
            .arg(&program)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = writer.stdin.take().unwrap();
        write!(input, "#!/bin/sh\n{script}\n").unwrap();
        drop(input);
        assert!(
            writer.wait().unwrap().success(),
            "the stand-in wasn't written"
        );
        program
    }

    fn ended(program: &std::path::Path) -> (Box<dyn Session>, Option<Heard>) {
        let (send, mut heard) = unbounded();
        let session = start(Cli::Claude, program, None, Runs::Unboxed, send).unwrap();
        let end = next(&mut heard);
        (session, end)
    }

    #[test]
    fn a_boxed_claudes_sign_in_lands_in_wovens_home_and_never_the_users() {
        use crate::wall;
        let ours = wall::claude_home();
        assert_eq!(
            wall::cli_home(Cli::Claude),
            (ours.clone(), Some(ours.join(".claude.json")))
        );
        let user = std::env::temp_dir().join(format!("ilo-user-home-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&user);
        std::fs::create_dir_all(&user).unwrap();
        let program = stand_in(
            "home",
            r#"home="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
               mkdir -p "$home" && : > "$home/.credentials.json""#,
        );
        let ran = crate::child::command(&program)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env("HOME", &user)
            .envs(wall::claude_sets())
            .status()
            .unwrap();
        assert!(ran.success());
        assert!(
            !user.join(".claude").exists(),
            "the user's ~/.claude gained its sign-in"
        );
        assert!(
            ours.join(".credentials.json").exists(),
            "the box's home has no sign-in"
        );
        _ = std::fs::remove_dir_all(&user);
        _ = std::fs::remove_dir_all(&ours);
    }

    #[test]
    fn a_boxed_claude_is_signed_in_only_while_its_boxs_file_is_there() {
        use crate::ready::{Ready, claude_signed_in_here};
        let folder = std::env::temp_dir().join(format!("ilo-kept-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let kept = folder.join(".credentials.json");
        _ = std::fs::remove_file(&kept);
        assert_eq!(claude_signed_in_here(Some(&kept)), Ready::SignedOut);
        std::fs::write(&kept, "").unwrap();
        assert_eq!(claude_signed_in_here(Some(&kept)), Ready::SignedIn);
        assert_eq!(claude_signed_in_here(None), Ready::SignedIn);
        _ = std::fs::remove_dir_all(&folder);
    }

    fn status_stand_in(name: &str) -> PathBuf {
        let home = crate::wall::claude_home();
        stand_in(
            name,
            &format!(
                r#"[ "$1 $2 $3" = "auth status --json" ] || exit 9
                   if [ -n "$ANTHROPIC_AUTH_TOKEN$CLAUDE_CODE_OAUTH_TOKEN$ANTHROPIC_API_KEY" ]; then
                     echo '{{"loggedIn": true, "authMethod": "oauth_token"}}'
                   elif [ "$CLAUDE_CONFIG_DIR" = '{}' ] && [ -n "$SIGNED_IN_HERE" ]; then
                     echo '{{"loggedIn": true, "authMethod": "claude.ai"}}'
                   else
                     echo '{{"loggedIn": false, "authMethod": "none"}}'
                   fi"#,
                home.display()
            ),
        )
    }

    fn app_env() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
        [
            ("ANTHROPIC_AUTH_TOKEN", "made-up-token"),
            ("CLAUDE_CODE_OAUTH_TOKEN", "made-up-oauth"),
            ("ANTHROPIC_API_KEY", "made-up-key"),
            ("PATH", "/usr/bin:/bin"),
            ("CLAUDE_CONFIG_DIR", "/made/up/users/.claude"),
        ]
        .into_iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect()
    }

    fn box_file(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ilo-status-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let kept = folder.join(".credentials.json");
        std::fs::write(&kept, "").unwrap();
        kept
    }

    #[test]
    fn a_boxed_claude_isnt_signed_in_by_a_token_the_app_inherited() {
        use crate::ready::{Ready, claude_status};
        let program = status_stand_in("token-status");
        let kept = box_file("token");
        let asked = claude_status(&program, None, Some(&kept), app_env()).unwrap();
        assert_eq!(
            asked,
            Ready::SignedOut,
            "a token in the app's environment reached the boxed status check"
        );
        _ = std::fs::remove_dir_all(kept.parent().unwrap());
    }

    #[test]
    fn a_boxed_claude_is_asked_about_the_boxs_own_home() {
        use crate::ready::{Ready, claude_status};
        let program = status_stand_in("home-status");
        let kept = box_file("home");
        let mut sets = app_env();
        sets.retain(|(name, _)| !name.to_string_lossy().contains("TOKEN"));
        sets.retain(|(name, _)| name != "ANTHROPIC_API_KEY");
        let unkept = || {
            sets.iter()
                .cloned()
                .chain([("SIGNED_IN_HERE".into(), "1".into())])
        };
        assert_eq!(
            claude_status(&program, None, Some(&kept), unkept()).unwrap(),
            Ready::SignedOut,
            "a name the box doesn't keep reached the status check"
        );
        let runner_kept = crate::runner::CLAUDE_WALLED[0];
        let kept_sets = sets
            .iter()
            .cloned()
            .chain([(runner_kept.into(), "1".into())]);
        let mut script = std::fs::read_to_string(&program).unwrap();
        script = script.replace("$SIGNED_IN_HERE", &format!("${runner_kept}"));
        let program = stand_in("home-status-kept", script.trim_start_matches("#!/bin/sh\n"));
        assert_eq!(
            claude_status(&program, None, Some(&kept), kept_sets).unwrap(),
            Ready::SignedIn,
            "the box's own home and kept names weren't what claude was asked with"
        );
        _ = std::fs::remove_dir_all(kept.parent().unwrap());
    }

    #[test]
    fn the_boxed_status_check_keeps_only_what_the_box_keeps() {
        use crate::ready::boxed_env;
        let kept: Vec<String> = (boxed_env(Cli::Claude, app_env()).into_iter())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(kept, ["PATH", "CLAUDE_CONFIG_DIR"]);
    }

    #[test]
    fn a_boxed_sign_in_that_saved_nothing_says_so_instead_of_looping() {
        let folder = std::env::temp_dir().join(format!("ilo-finished-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let kept = folder.join(".credentials.json");
        _ = std::fs::remove_file(&kept);
        assert_eq!(
            claude_finished(Some(&kept)),
            Ended::Failed(Some(not_kept()))
        );
        std::fs::write(&kept, "").unwrap();
        assert_eq!(claude_finished(Some(&kept)), Ended::Done);
        assert_eq!(claude_finished(None), Ended::Done);
        let row = shown(
            Cli::Claude,
            crate::ready::Ready::SignedOut,
            &Row::Failed(Some(not_kept())),
        );
        assert_eq!(row.line, not_kept());
        assert_eq!(row.offer, Offer::TryAgain);
        _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_boxed_sign_out_removes_its_file_and_runs_nothing() {
        let program = stand_in("logout", r#"touch "$0.ran""#);
        let ran = program.with_extension("ran");
        let kept = program.with_file_name(".credentials.json");
        std::fs::write(&kept, "").unwrap();
        assert_eq!(
            super::sign_out(Cli::Claude, &program, None, Some(&kept)),
            Ok(())
        );
        assert!(!kept.exists(), "the box's file is still there");
        assert!(!ran.exists(), "Sign Out ran the program");
        assert_eq!(
            super::sign_out(Cli::Claude, &program, None, Some(&kept)),
            Ok(())
        );
        assert_eq!(super::sign_out(Cli::Claude, &program, None, None), Ok(()));
        assert!(ran.exists(), "unboxed, Sign Out didn't run claude's own");
    }

    #[test]
    fn claude_signs_in_with_its_own_command_and_no_input() {
        let program = stand_in(
            "done",
            r#"[ "$1 $2" = "auth login" ] || exit 9
               read code && exit 8
               exit 0"#,
        );
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Done)));
    }

    #[test]
    fn claude_failing_says_its_last_line_unless_it_might_hold_a_code() {
        let program = stand_in(
            "words",
            "echo 'Opening the sign-in page' >&2; echo 'Login failed: the request timed out' >&2; exit 1",
        );
        let said = Some("Login failed: the request timed out".to_string());
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Failed(said))));
        let program = stand_in(
            "code",
            "echo 'Paste code here if prompted > made-up-code-7Q2X9' >&2; exit 1",
        );
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Failed(None))));
    }

    #[test]
    fn cancel_ends_claudes_sign_in() {
        let program = stand_in("wait", "exec tail -f /dev/null");
        let (send, mut heard) = unbounded();
        let mut session = start(Cli::Claude, &program, None, Runs::Unboxed, send).unwrap();
        session.cancel();
        assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Cancelled)));
    }

    #[test]
    fn sign_out_runs_claudes_own_command() {
        let program = stand_in("out", r#"[ "$1 $2" = "auth logout" ] || exit 9"#);
        assert_eq!(sign_out(Cli::Claude, &program, None, None), Ok(()));
        let program = stand_in("out-failed", "echo 'Not signed in' >&2; exit 1");
        let failed = Err(Some("Not signed in".to_string()));
        assert_eq!(sign_out(Cli::Claude, &program, None, None), failed);
    }
}

#[test]
fn a_row_says_its_state_and_offers_what_comes_next() {
    use crate::ready::Ready;
    let row = |cli, ready, row: Row| shown(cli, ready, &row);
    let says = |line: &str, offer| Shown {
        line: line.into(),
        offer,
    };
    let agy = Cli::Agy;
    assert_eq!(
        row(agy, Ready::Unknown, Row::Idle),
        says("Checking…", Offer::Nothing)
    );
    assert_eq!(
        row(agy, Ready::NotFound, Row::Idle),
        says("Not installed", Offer::Get)
    );
    assert_eq!(
        row(agy, Ready::NeedsUpdate, Row::Idle),
        says("Needs an update", Offer::Update)
    );
    assert_eq!(Offer::Update.label(agy).as_deref(), Some("How to Update"));
    let out = row(agy, Ready::SignedOut, Row::Idle);
    assert_eq!(out, says("Not signed in", Offer::SignIn));
    let signing = row(agy, Ready::SignedOut, Row::SigningIn);
    assert_eq!(signing, says(super::CLAUDE_WAITING, Offer::Cancel));
    let signed = row(agy, Ready::SignedIn, Row::Idle);
    assert_eq!(signed, says("Signed in", Offer::SignedIn));
    let claude = row(Cli::Claude, Ready::SignedIn, Row::Idle);
    assert_eq!(claude, says("Signed in", Offer::SignedIn));
    let said = Row::Failed(Some("Your workspace doesn't allow Antigravity".into()));
    let failed = row(agy, Ready::SignedOut, said.clone());
    assert_eq!(
        failed,
        says("Your workspace doesn't allow Antigravity", Offer::TryAgain)
    );
    let failed = row(agy, Ready::SignedOut, Row::Closed);
    assert_eq!(failed, says("The sign-in didn't finish", Offer::TryAgain));
    let code = row(Cli::Claude, Ready::SignedOut, Row::Failed(None));
    assert_eq!(code.line, "Run claude auth login in a terminal");
    assert_eq!(&code.line[code.command().unwrap()], CLAUDE_SIGN_IN);
    assert_eq!(code.offer, Offer::TryAgain);
    let terminal = row(agy, Ready::SignedOut, Row::Failed(None));
    assert_eq!(terminal.line, "Run agy in a terminal");
    assert_eq!(&terminal.line[terminal.command().unwrap()], AGY_SIGN_IN);
    assert_eq!(terminal.offer, Offer::TryAgain);
    assert_eq!(
        row(
            Cli::Claude,
            Ready::SignedOut,
            Row::Failed(Some("Run agy in a terminal".into()))
        )
        .command(),
        Some(4..7),
        "a line is a command by its words alone"
    );
    assert_eq!(says("Signed in", Offer::SignedIn).command(), None);
    let not_out = row(agy, Ready::SignedIn, Row::Failed(None));
    assert_eq!(not_out, says("Couldn't sign out", Offer::SignedIn));
    let out = row(agy, Ready::SignedIn, Row::SigningOut);
    assert_eq!(out, says("Signing out…", Offer::Nothing));
    let claude = Cli::Claude;
    let missing = row(claude, Ready::NotFound, Row::Idle);
    assert_eq!(
        missing,
        says("Installs Anthropic's Claude Code", Offer::Install)
    );
    assert_eq!(
        Offer::Install.label(claude).as_deref(),
        Some("Install and Sign In")
    );
    let installing = row(claude, Ready::NotFound, Row::Installing);
    assert_eq!(installing, says("Installing Claude Code", Offer::Cancel));
    let offline = Row::InstallFailed(Some(crate::install::OFFLINE.into()));
    assert_eq!(
        row(claude, Ready::NotFound, offline),
        says("You're offline.", Offer::TryInstall)
    );
    let said = Row::InstallFailed(Some("a made-up reason".into()));
    assert_eq!(
        row(claude, Ready::NotFound, said),
        says(
            "Couldn't install Claude Code: a made-up reason.",
            Offer::TryInstall
        )
    );
    let failed = row(claude, Ready::NotFound, Row::InstallFailed(None));
    assert_eq!(
        failed,
        says("Couldn't install Claude Code.", Offer::TryInstall)
    );
    assert_eq!(
        Offer::TryInstall.label(claude).as_deref(),
        Some("Try Again")
    );
}

#[test]
fn antigravity_signs_in_in_its_own_window_and_out_there_too() {
    let (send, _heard) = unbounded();
    let program = std::path::Path::new("/nonexistent/agy");
    let started = start(Cli::Agy, program, None, Runs::Unboxed, send);
    assert_eq!(
        started.err().map(|error| error.kind()),
        Some(std::io::ErrorKind::Unsupported)
    );
    assert_eq!(
        sign_out(Cli::Agy, program, None, None),
        Err(Some(AGY_SIGN_OUT.into()))
    );
    assert!(!Cli::Agy.signs_in_boxed());
    assert_eq!(box_file(Cli::Agy), None);
    assert_eq!(sign_in_title(Cli::Agy), "Sign in to Antigravity");
}

#[test]
fn antigravitys_models_are_listed_once_each_without_their_effort() {
    let said = "gemini-4-neon-high\tGemini 4 Neon (High)\n\
                gemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\n\
                gemini-4-neon-low\tGemini 4 Neon (Low)\n\
                gemini-4-carbon-medium\tGemini 4 Carbon (Medium)\n\
                gemini-4-hydrogen-max\tGemini 4 Hydrogen (Max)\n\
                gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
                claude-opus-5-5-low\tClaude Opus 5.5 (Low)\n\
                claude-opus-5-5-high\tClaude Opus 5.5 (High)\n";
    let models = crate::ready::agy_listed(&format!("Fetching available models...\n{said}"));
    let pairs = |list: &[(String, String)]| {
        list.iter()
            .map(|(id, name)| format!("{id}={name}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pairs(&models.listed),
        [
            "gemini-4-neon=Gemini 4 Neon",
            "gemini-4-carbon=Gemini 4 Carbon",
            "gemini-4-hydrogen=Gemini 4 Hydrogen"
        ]
    );
    assert_eq!(pairs(&models.more), ["claude-opus-5-5=Claude Opus 5.5"]);
    assert_eq!(models.default_id.as_deref(), Some("gemini-4-neon"));
    assert_eq!(models.default.as_deref(), Some("Gemini 4 Neon"));
    let caps = Cli::Agy.caps();
    assert_eq!((caps.maker, caps.assistant), ("Google", "Antigravity"));
    assert_eq!(caps.efforts, ["low", "medium", "high", "xhigh", "max"]);
    for name in ["Gemini 4 Neon", "Gemini 4 Carbon", "Gemini 4 Hydrogen"] {
        assert_eq!(caps.effort_default(name), Some("medium"), "{name}");
    }
    assert_eq!(crate::ready::agy_listed("Error: Please sign in").listed, []);
}
