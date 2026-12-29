use std::io::{Read, Write};
use std::process::ExitCode;

use polyhook::{CallerKind, HookEvent, HookResponse};

use crate::handle::handle;
use crate::{HookError, Merge};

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
