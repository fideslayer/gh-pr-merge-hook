//! A crashed merge check still blocks, and its block text names where to report it.

use gh_pr_merge_hook::{HookEvent, HookResponse, handle, handle_with_report};

const MERGE: &str = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"gh pr merge 5"},"session_id":"s"}"#;

fn merge_event() -> HookEvent {
    polyhook::read_from(&mut MERGE.as_bytes()).unwrap()
}

fn block_message(response: Option<HookResponse>) -> String {
    match response {
        Some(HookResponse::BlockResponse(block)) => block.message,
        other => panic!("expected a block, got {other:?}"),
    }
}

#[test]
fn crashed_check_still_blocks() {
    let response = handle_with_report(
        "https://example.com/acme/tool/issues",
        &merge_event(),
        |_, _| panic!("boom"),
    );
    let message = block_message(response);
    assert!(
        message.contains("The merge check crashed, so the merge was blocked."),
        "{message}"
    );
}

#[test]
fn text_holds_the_caller_url() {
    let response = handle_with_report(
        "https://example.com/acme/tool/issues",
        &merge_event(),
        |_, _| panic!("boom"),
    );
    let message = block_message(response);
    assert!(
        message.ends_with("report it at https://example.com/acme/tool/issues."),
        "{message}"
    );
}

#[test]
fn without_url_it_names_the_program() {
    let response = handle(&merge_event(), |_, _| panic!("boom"));
    let message = block_message(response);
    assert!(
        message.ends_with("report it in the repository of the program that runs this hook."),
        "{message}"
    );
    assert!(
        !message.contains("github.com/fideslayer/gh-pr-merge-hook"),
        "{message}"
    );
}
