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

mod error;
mod merge;
mod shell;

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;

pub use error::HookError;
pub use merge::{Merge, Strategy, Via};
pub use polyhook::{CallerKind, HookEvent, HookEventEvent, HookResponse};

/// Every pull request merge in a shell command, in the order written. A command
/// that cannot be parsed has none here; [`handle`] blocks it instead.
pub fn detect(command: &str) -> Vec<Merge> {
    try_detect(command).unwrap_or_default()
}

/// `None` when the command cannot be parsed, so it cannot be checked.
fn try_detect(command: &str) -> Option<Vec<Merge>> {
    Some(
        shell::gh_calls(command)?
            .into_iter()
            .filter_map(merge::parse)
            .collect(),
    )
}

/// Run `check` for each merge in `event`. `None` means the event merges nothing.
///
/// The first block wins. A panic in `check` blocks the merge. A shell command
/// that cannot be read, or has no string `command`, is blocked unchecked.
pub fn handle(
    event: &HookEvent,
    mut check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> Option<HookResponse> {
    if event.event != HookEventEvent::ToolBefore {
        return None;
    }
    let merges = match event.tool.as_deref() {
        Some("bash") => {
            let unchecked = |reason| {
                Some(HookResponse::block(
                    &HookError::Unchecked(reason).to_string(),
                ))
            };
            let Some(command) = event
                .input
                .as_ref()
                .and_then(|input| input.get("command"))
                .and_then(|command| command.as_str())
            else {
                return unchecked("the hook event has no string `command`");
            };
            match try_detect(command) {
                Some(merges) => merges,
                None => return unchecked("the shell syntax could not be parsed"),
            }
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

/// The whole hook binary: read stdin, call `check` for each merge, answer.
pub fn run(check: impl FnMut(&Merge, &HookEvent) -> HookResponse) -> ExitCode {
    let mut raw = Vec::new();
    let event = std::io::stdin()
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())
        .and_then(|_| polyhook::read_from(&mut raw.as_slice()));
    let event = match event {
        Ok(event) => event,
        Err(cause) => {
            let error = HookError::unreadable(&raw, cause);
            // Exit 2 blocks. Only input that can be a merge does, so a bad
            // payload does not stop every other command.
            return report(&error);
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
        Err(e) => report(&HookError::Respond(e.to_string())),
    }
}

/// Print the error and give the exit code that goes with it.
fn report(error: &HookError) -> ExitCode {
    eprintln!("gh-pr-merge-hook: {error}");
    ExitCode::from(if error.blocks() { 2 } else { 0 })
}
