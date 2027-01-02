//! A crashed merge check blocks the merge and names the panic message.

use gh_pr_merge_hook::{HookResponse, handle};

fn block_text(
    check: impl FnMut(&gh_pr_merge_hook::Merge, &polyhook::HookEvent) -> HookResponse,
) -> String {
    let json = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"gh pr merge 5"},"session_id":"s"}"#;
    let event = polyhook::read_from(&mut json.as_bytes()).unwrap();
    match handle(&event, check) {
        Some(HookResponse::BlockResponse(block)) => block.message,
        _ => panic!("a crashed check must block the merge"),
    }
}

#[test]
fn a_crashed_check_blocks_with_its_cause() {
    let text = block_text(|_, _| panic!("token expired"));
    assert!(text.contains("crashed"), "{text}");
    assert!(text.ends_with("Cause: token expired"), "{text}");
}

#[test]
fn a_formatted_panic_message_is_the_cause() {
    let text = block_text(|_, _| panic!("code {}", 7));
    assert!(text.ends_with("Cause: code 7"), "{text}");
}

#[test]
fn a_panic_payload_that_is_not_text_says_so() {
    let text = block_text(|_, _| std::panic::panic_any(7_u32));
    assert!(text.contains("crashed"), "{text}");
    assert!(
        text.ends_with("The panic payload is not text, so it has no cause."),
        "{text}"
    );
}

#[test]
fn a_cause_redacts_urls_and_tokens() {
    let text = block_text(|_, _| {
        panic!("auth ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa failed at https://api.example.com/x")
    });
    assert!(
        text.ends_with("Cause: auth [redacted] failed at [url]"),
        "{text}"
    );
}

#[test]
fn a_cause_is_at_most_200_characters() {
    let text = block_text(|_, _| panic!("{}", "word ".repeat(100)));
    let cause = text.split("Cause: ").nth(1).unwrap();
    assert_eq!(cause.chars().count(), 200, "{text}");
}
