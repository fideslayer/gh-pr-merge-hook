//! Every failure the hook reports: its cause, what happened to the command and
//! what to do next.

use std::fmt;

use crate::merge;

/// Where to report a fault of the hook.
const REPORT: &str = "report it at https://github.com/fideslayer/gh-pr-merge-hook/issues";

/// A failure of the hook itself. Its message is for the agent that ran it.
#[derive(Debug)]
pub enum HookError {
    /// The hook event could not be read.
    Unreadable {
        cause: String,
        /// The raw input names a merge, so it must not run unchecked.
        may_merge: bool,
    },
    /// The answer to the agent could not be written.
    Respond(String),
    /// The merge check panicked.
    CheckCrashed,
    /// A shell command could not be checked, so it was blocked unchecked.
    Unchecked(&'static str),
}

impl HookError {
    /// The error for input that is not a readable hook event.
    ///
    /// The match is on text, so it can take another command for a merge.
    pub fn unreadable(raw: &[u8], cause: String) -> Self {
        let text = String::from_utf8_lossy(raw);
        let may_merge = (text.contains("gh") && text.to_lowercase().contains("merge"))
            || merge::mentions_mcp_merge(&text);
        Self::Unreadable { cause, may_merge }
    }

    /// Must the command be stopped?
    pub fn blocks(&self) -> bool {
        !matches!(
            self,
            Self::Unreadable {
                may_merge: false,
                ..
            }
        )
    }
}

impl fmt::Display for HookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable {
                cause,
                may_merge: true,
            } => write!(
                f,
                "cannot read the hook event: {cause}. The command may be a merge, so it was \
                 blocked unchecked. This is a fault of the hook, not of the command: {REPORT}."
            ),
            Self::Unreadable {
                cause,
                may_merge: false,
            } => write!(
                f,
                "cannot read the hook event: {cause}. It does not look like a merge, so it was \
                 allowed unchecked. If it merges a pull request, {REPORT}."
            ),
            Self::Respond(cause) => write!(
                f,
                "cannot write the answer: {cause}. The command was blocked. Run it again, and \
                 if it fails again, {REPORT}."
            ),
            Self::CheckCrashed => write!(
                f,
                "The merge check crashed, so the merge was blocked. This is a fault of the \
                 check, not of the command: report it to the owner of this hook."
            ),
            Self::Unchecked(reason) => write!(
                f,
                "cannot check the command: {reason}. The command was blocked unchecked. If it \
                 is safe, {REPORT}."
            ),
        }
    }
}

impl std::error::Error for HookError {}
