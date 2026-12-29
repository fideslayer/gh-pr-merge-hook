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
mod handle;
mod merge;
mod run;
mod shell;

pub use error::HookError;
pub use handle::handle;
pub use merge::{Merge, Strategy, Via};
pub use polyhook::{CallerKind, HookEvent, HookEventEvent, HookResponse};
pub use run::run;

/// Every pull request merge in a shell command, in the order written.
pub fn detect(command: &str) -> Vec<Merge> {
    shell::gh_calls(command)
        .into_iter()
        .filter_map(merge::parse)
        .collect()
}
