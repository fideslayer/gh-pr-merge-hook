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

use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;

pub use error::HookError;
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
/// The first block wins. A panic in `check` blocks the merge. A Bash event whose
/// `command` is neither a string nor an array of strings is blocked unchecked.
pub fn handle(
    event: &HookEvent,
    check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> Option<HookResponse> {
    handle_body(None, event, check)
}

/// Like [`handle`], and a panic in `check` names `report_url` as where to report it.
pub fn handle_with_report(
    report_url: &str,
    event: &HookEvent,
    check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> Option<HookResponse> {
    handle_body(Some(report_url), event, check)
}

fn handle_body(
    report_url: Option<&str>,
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
        let response =
            catch_unwind(AssertUnwindSafe(|| check(&merge, event))).unwrap_or_else(|payload| {
                // shortcut: only `&str` and `String` panic messages are read, other payloads show no cause.
                let cause = payload
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
                let text = error::crashed(report_url);
                let text = match cause {
                    Some(cause) => format!("{text} Cause: {cause}"),
                    None => text,
                };
                HookResponse::block(&text)
            });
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
    run_body(None, check)
}

/// Like [`run`], and a panic in `check` names `report_url` as where to report it.
pub fn run_with_report(
    report_url: &str,
    check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> ExitCode {
    run_body(Some(report_url), check)
}

fn run_body(
    report_url: Option<&str>,
    check: impl FnMut(&Merge, &HookEvent) -> HookResponse,
) -> ExitCode {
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

    let response = match handle_body(report_url, &event, check) {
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
    // A short answer stays in the stdout buffer, so only a flush shows that the
    // write failed. An unwritten deny lets the command run.
    let written = polyhook::respond(&response)
        .map_err(|e| e.to_string())
        .and_then(|()| std::io::stdout().flush().map_err(|e| e.to_string()));
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(cause) => report(&HookError::Respond(cause)),
    }
}

/// Print the error and give the exit code that goes with it.
fn report(error: &HookError) -> ExitCode {
    eprintln!("gh-pr-merge-hook: {error}");
    ExitCode::from(if error.blocks() { 2 } else { 0 })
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
