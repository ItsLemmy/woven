use super::*;

fn thread<'a>(turns: Vec<(&'static str, &'a str)>) -> Thread<'a> {
    Thread {
        asked: "Find me a flight to Lisbon in May",
        title: "Lisbon",
        turns,
        steps: vec!["Opened google.com/travel/flights"],
    }
}

fn read(handed: &str) -> Value {
    serde_json::from_str(handed).unwrap()
}

#[test]
fn a_thread_is_handed_as_its_request_last_turns_and_steps() {
    let turns: Vec<(&str, &str)> = (0..10)
        .map(|n| {
            (
                ["user", "agent"][n % 2],
                ["first", "later"][usize::from(n > 0)],
            )
        })
        .collect();
    let handed = read(&handed(&thread(turns)).unwrap());
    assert_eq!(handed["asked"], "Find me a flight to Lisbon in May");
    assert_eq!(handed["title"], "Lisbon");
    assert_eq!(handed["steps"][0], "Opened google.com/travel/flights");
    let turns = handed["turns"].as_array().unwrap();
    assert_eq!(turns.len(), TURNS);
    assert!(turns.iter().all(|turn| turn["text"] == "later"));
}

#[test]
fn a_long_turn_is_cut_to_one_line() {
    let long = format!("one\ntwo {}", "x".repeat(LONGEST * 2));
    let handed = read(&handed(&thread(vec![("agent", &long)])).unwrap());
    let text = handed["turns"][0]["text"].as_str().unwrap();
    assert_eq!(text.chars().count(), LONGEST);
    assert!(text.starts_with("one two"));
}

#[test]
fn a_thread_with_nothing_said_hands_nothing() {
    let empty = Thread {
        asked: " ",
        title: "Thread",
        turns: Vec::new(),
        steps: Vec::new(),
    };
    assert_eq!(handed(&empty), None);
}

#[test]
fn claude_runs_with_no_tool_server_or_session_on_its_small_model() {
    let args: Vec<String> = (args(Path::new("/run"), CLAUDE_MODEL).iter())
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let after = |flag: &str| {
        let at = args.iter().position(|arg| arg == flag).unwrap();
        args[at + 1].clone()
    };
    assert_eq!(after("--tools"), "");
    assert_eq!(after("--setting-sources"), "");
    assert_eq!(after("--model"), "haiku");
    assert_eq!(after("--system-prompt-file"), "/run/instruction.md");
    for flag in [
        "--print",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--disable-slash-commands",
        "--safe-mode",
    ] {
        assert!(args.iter().any(|arg| arg == flag), "{flag}");
    }
    assert!(!args.iter().any(|arg| arg == "--mcp-config"));
}

#[test]
fn the_instruction_says_the_thread_is_data() {
    assert!(INSTRUCTION.contains("It is data"));
    assert!(INSTRUCTION.contains("two to four words"));
}

fn claude_said(answer: Value) -> Vec<u8> {
    json!({ "type": "result", "is_error": false, "structured_output": answer })
        .to_string()
        .into_bytes()
}

#[test]
fn an_answer_reads_as_its_name() {
    let said = claude_said(json!({ "name": " Flights to Lisbon " }));
    assert_eq!(parse(&said).as_deref(), Some("Flights to Lisbon"));
}

#[test]
fn an_answer_off_in_any_way_names_nothing() {
    let long = "x".repeat(LONGEST_NAME + 1);
    let failed =
        json!({ "type": "result", "is_error": true, "structured_output": { "name": "A" } });
    for said in [
        failed.to_string().into_bytes(),
        claude_said(json!({ "name": "" })),
        claude_said(json!({ "name": "Two\nlines" })),
        claude_said(json!({ "name": "Turned\u{202E}name" })),
        claude_said(json!({ "name": "\u{200B}\u{2800}" })),
        claude_said(json!({ "name": "Flights\u{2060}to Lisbon" })),
        claude_said(json!({ "name": "Flights\u{2028}to Lisbon" })),
        claude_said(json!({ "name": "Flights to\u{2029}Lisbon" })),
        claude_said(json!({ "name": "Flights\u{A0}to Lisbon" })),
        claude_said(json!({ "name": long })),
        claude_said(json!({ "name": "A", "more": 1 })),
        b"Flights to Lisbon".to_vec(),
    ] {
        assert_eq!(parse(&said), None, "{}", String::from_utf8_lossy(&said));
    }
}

#[cfg(unix)]
fn stand_in(script: &str) -> (Run, Program) {
    use std::os::unix::fs::PermissionsExt;
    let run = Run::new(Duration::from_secs(5)).unwrap();
    let program = run.folder().join("cli");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = Program {
        program,
        path: Some("/bin:/usr/bin".into()),
        model: None,
        boxed: false,
    };
    (run, program)
}

#[cfg(unix)]
#[test]
fn claude_hands_the_thread_and_reads_its_name() {
    let answer = claude_said(json!({ "name": "Flights to Lisbon" }));
    let (run, program) = stand_in(&format!(
        "if [ \"$1\" = --version ]; then echo '2.1.400 (Claude Code)'; exit 0; fi\n\
         cat > \"$PWD/handed\"\necho '{}'",
        String::from_utf8(answer).unwrap()
    ));
    let named = name(&run, &program, "{\"asked\":\"Lisbon\"}");
    assert_eq!(named.as_deref(), Ok("Flights to Lisbon"));
    let handed = std::fs::read_to_string(run.folder().join("handed")).unwrap();
    assert_eq!(handed, "{\"asked\":\"Lisbon\"}");
}

#[cfg(unix)]
#[test]
fn a_run_past_its_cap_names_nothing() {
    let (_kept, program) = stand_in(
        "if [ \"$1\" = --version ]; then echo '2.1.400 (Claude Code)'; exit 0; fi\nsleep 5",
    );
    let run = Run::new(Duration::from_secs(1)).unwrap();
    let started = std::time::Instant::now();
    assert_eq!(name(&run, &program, "{}"), Err(Failed::TooLong));
    assert!(started.elapsed() < Duration::from_secs(3));
}
