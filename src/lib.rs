//! Calls your Rust function when an AI coding agent is about to merge a GitHub
//! pull request. Hook input and output go through [`polyhook`].
//!
//! The library only detects the merge. Your callback decides what happens.
//!
//! ```no_run
//! use gh_pr_merge_hook::{run, HookResponse};
//!
//! fn main() -> std::process::ExitCode {
//!     run(|merge, _event| HookResponse::block(&format!("checks missing for {:?}", merge.pr)))
//! }
//! ```
//!
//! This is a guardrail for cooperative agents, not a security boundary. A
//! command that hides `gh` (a variable, an alias, a script file) is not seen.

mod merge;
mod shell;

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;

pub use merge::{Merge, Strategy, Via};
pub use polyhook::{CallerKind, HookEvent, HookEventEvent, HookResponse};

/// Every pull request merge in a shell command, in the order written.
pub fn detect(command: &str) -> Vec<Merge> {
    shell::gh_calls(command)
        .into_iter()
        .filter_map(merge::parse)
        .collect()
}

/// Run `check` for each merge in `event`. `None` means the event merges nothing.
///
/// The first block wins. A panic in `check` blocks the merge.
pub fn handle(
    event: &HookEvent,
    mut check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> Option<HookResponse> {
    if event.event != HookEventEvent::ToolBefore {
        return None;
    }
    let merges = match event.tool.as_deref() {
        Some("bash") => detect(event.input.as_ref()?.get("command")?.as_str()?),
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
            .unwrap_or_else(|_| HookResponse::block("The merge check crashed."));
        match response {
            HookResponse::BlockResponse(_) => return Some(response),
            HookResponse::ApproveResponse(_) if verdict.is_some() => {}
            _ => verdict = Some(response),
        }
    }
    verdict
}

/// The whole hook binary: read stdin, call `check` for each merge, answer.
pub fn run(check: impl FnMut(&Merge, &HookEvent) -> HookResponse) -> ExitCode {
    let mut raw = Vec::new();
    let event = std::io::stdin()
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())
        .and_then(|_| polyhook::read_from(&mut raw.as_slice()));
    let event = match event {
        Ok(event) => event,
        Err(e) => {
            eprintln!("gh-pr-merge-hook: cannot read the hook event: {e}");
            // Exit 2 blocks. Do it only for input that can be a merge, so a
            // bad payload does not stop every other command.
            let text = String::from_utf8_lossy(&raw);
            let may_merge = (text.contains("gh") && text.to_lowercase().contains("merge"))
                || merge::mentions_mcp_merge(&text);
            if may_merge {
                eprintln!("gh-pr-merge-hook: the merge was not checked, so it is blocked");
                return ExitCode::from(2);
            }
            return ExitCode::SUCCESS;
        }
    };

    let response = match handle(&event, check) {
        None | Some(HookResponse::ApproveResponse(_)) => {
            // polyhook turns "approve" into permissionDecision "allow" for
            // these callers, which skips the user's permission prompt. Silence
            // means "no opinion".
            if matches!(
                event.caller,
                CallerKind::ClaudeCode
                    | CallerKind::Codex
                    | CallerKind::Pi
                    | CallerKind::Dsh
                    | CallerKind::Unknown
            ) {
                return ExitCode::SUCCESS;
            }
            HookResponse::approve()
        }
        Some(response) => response,
    };
    match polyhook::respond(&response) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gh-pr-merge-hook: cannot write the response: {e}");
            ExitCode::from(2)
        }
    }
}
