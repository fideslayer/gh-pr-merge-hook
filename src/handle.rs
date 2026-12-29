use std::panic::{AssertUnwindSafe, catch_unwind};

use polyhook::{HookEvent, HookEventEvent, HookResponse};

use crate::merge;
use crate::{HookError, Merge, detect};

/// Run `check` for each merge in `event`. `None` means the event merges nothing.
///
/// The first block wins. A panic in `check` blocks the merge. A Bash event whose
/// `command` is neither a string nor an array of strings is blocked unchecked.
pub fn handle(
    event: &HookEvent,
    mut check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> Option<HookResponse> {
    if event.event != HookEventEvent::ToolBefore {
        return None;
    }
    let merges = match event.tool.as_deref() {
        Some("bash") => {
            let command = event
                .input
                .as_ref()
                .and_then(|input| input.get("command"))
                .and_then(bash_command);
            let Some(command) = command else {
                let message = "cannot check the command: the hook event has no usable `command`. \
                               The command was blocked unchecked.";
                return Some(HookResponse::block(message));
            };
            detect(&command)
        }
        Some(tool) if merge::is_mcp_merge(tool) => {
            let mut merge = merge::mcp(event.input.as_ref().unwrap_or(&serde_json::Map::new()));
            merge.auto = tool.ends_with("enable_pr_auto_merge");
            vec![merge]
        }
        _ => return None,
    };
    let mut verdict = None;
    for merge in merges {
        let response = catch_unwind(AssertUnwindSafe(|| check(&merge, event)))
            .unwrap_or_else(|_| HookResponse::block(&HookError::CheckCrashed.to_string()));
        match response {
            HookResponse::BlockResponse(_) => return Some(response),
            HookResponse::ApproveResponse(_) if verdict.is_some() => {}
            _ => verdict = Some(response),
        }
    }
    verdict
}

/// The command as one shell string. An array of words is quoted word by word, so a
/// word that is itself a command, such as `gh pr merge 5`, is still read as one.
fn bash_command(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(command) => Some(command.clone()),
        serde_json::Value::Array(words) => words
            .iter()
            .map(|word| word.as_str().map(shell_quote))
            .collect::<Option<Vec<_>>>()
            .map(|words| words.join(" ")),
        _ => None,
    }
}

/// One word in single quotes, so the shell reads it as one word.
fn shell_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}
