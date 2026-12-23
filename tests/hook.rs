//! Runs the example binary the way an agent runs a hook.

use std::io::Write;
use std::process::{Command, Stdio};

fn hook(payload: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--example", "block_merges"])
        .env_remove("POLYHOOK_CALLER")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

fn claude(command: &str) -> (i32, String) {
    hook(&format!(
        r#"{{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{{"command":"{command}"}},"session_id":"s"}}"#
    ))
}

#[test]
fn denies_a_merge() {
    let (code, out) = claude("gh pr merge 5");
    assert_eq!(code, 0);
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
}

#[test]
fn stays_silent_for_other_commands() {
    assert_eq!(claude("ls"), (0, String::new()));
}

#[test]
fn blocks_an_unreadable_merge_only() {
    assert_eq!(hook("not json: gh pr merge").0, 2);
    assert_eq!(hook("not json").0, 0);
}
