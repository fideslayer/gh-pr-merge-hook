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

fn mcp(tool: &str, input: &str) -> (i32, String) {
    hook(&format!(
        r#"{{"hook_event_name":"PreToolUse","tool_name":"{tool}","tool_input":{input},"session_id":"s"}}"#
    ))
}

#[test]
fn denies_an_mcp_merge() {
    let (code, out) = mcp(
        "mcp__fideslayer__registry__merge_pull_request",
        r#"{"owner":"o","repo":"r","pull_number":5}"#,
    );
    assert_eq!(code, 0);
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains(r#"repo=Some(\"o/r\")"#), "{out}");
}

#[test]
fn stays_silent_for_other_mcp_tools() {
    let (_, out) = mcp(
        "mcp__fideslayer__registry__get_pull_request",
        r#"{"owner":"o","repo":"r","pull_number":5}"#,
    );
    assert_eq!(out, "");
}

#[test]
fn reads_a_string_pull_number() {
    let (_, out) = mcp(
        "mcp__x__merge_pull_request",
        r#"{"owner":"o","repo":"r","pull_number":"7"}"#,
    );
    assert!(out.contains(r#"pr=Some(\"7\")"#), "{out}");
}

#[test]
fn reads_camel_case_pull_number() {
    let (_, out) = mcp(
        "mcp__github__merge_pull_request",
        r#"{"owner":"o","repo":"r","pullNumber":9}"#,
    );
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains(r#"pr=Some(\"9\")"#), "{out}");
    assert!(out.contains("auto=false"), "{out}");
}

#[test]
fn denies_an_mcp_merge_with_missing_fields_as_none() {
    let (_, out) = mcp("mcp__x__merge_pull_request", r#"{"owner":"o","repo":"r"}"#);
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains("pr=None"), "{out}");
    let (_, out) = mcp("mcp__x__merge_pull_request", "{}");
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains("pr=None repo=None"), "{out}");
}

#[test]
fn rejects_a_non_integer_pull_number() {
    for input in [
        r#"{"owner":"o","repo":"r","pull_number":5.5}"#,
        r#"{"owner":"o","repo":"r","pull_number":"abc"}"#,
        r#"{"owner":"o","repo":"r","pull_number":-3}"#,
    ] {
        let (_, out) = mcp("mcp__x__merge_pull_request", input);
        assert!(out.contains("pr=None"), "{input}: {out}");
    }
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
fn denies_an_mcp_auto_merge() {
    let (_, out) = mcp(
        "mcp__github__enable_pr_auto_merge",
        r#"{"owner":"o","repo":"r","pullNumber":5}"#,
    );
    assert!(out.contains(r#""permissionDecision":"deny""#), "{out}");
    assert!(out.contains("auto=true"), "{out}");
}

#[test]
fn blocks_an_unreadable_mcp_merge() {
    for tool in ["enable_pr_auto_merge", "merge_pull_request"] {
        let payload = format!(r#"{{"tool_name":"mcp__github__{tool}","tool_input":"#);
        assert_eq!(hook(&payload).0, 2, "{tool}");
    }
    assert_eq!(hook(r#"{"tool_name":"mcp__github__get_pull_request""#).0, 0);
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
