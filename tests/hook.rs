mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::hook;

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

#[test]
fn blocks_a_bash_event_with_no_string_command() {
    for input in [r#"{}"#, r#"{"command":5}"#, r#"{"command":[5]}"#] {
        let (code, out) = hook(&format!(
            r#"{{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{input},"session_id":"s"}}"#
        ));
        assert_eq!(code, 0, "{input}");
        assert!(
            out.contains(r#""permissionDecision":"deny""#),
            "{input}: {out}"
        );
        assert!(out.contains("cannot check the command"), "{input}: {out}");
    }
    // No tool_input at all: the event has no input map.
    let (code, out) =
        hook(r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","session_id":"s"}"#);
    assert_eq!(code, 0);
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains("cannot check the command"), "{out}");
}

#[test]
fn blocks_when_the_answer_cannot_be_written() {
    let mut child = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--example", "block_merges"])
        .env_remove("POLYHOOK_CALLER")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Close the read end first, so the hook cannot write its answer.
    drop(child.stdout.take());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"gh pr merge 5"},"session_id":"s"}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("cannot write the answer"), "{err}");
}

#[test]
fn allows_a_bash_array_that_is_no_merge() {
    let (code, out) = hook(
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":["git","status"]},"session_id":"s"}"#,
    );
    assert_eq!(code, 0);
    assert!(!out.contains("deny"), "{out}");
}

#[test]
fn denies_a_bash_array_that_is_a_merge() {
    let (code, out) = hook(
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":["gh","pr","merge","5"]},"session_id":"s"}"#,
    );
    assert_eq!(code, 0);
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
}
