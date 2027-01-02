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
    /// The merge check panicked. `cause` is its panic text, if the payload was text.
    CheckCrashed {
        cause: Option<String>,
        /// Where the caller reports a fault of the check.
        report_url: Option<String>,
    },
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
            Self::CheckCrashed { cause, report_url } => {
                let ending = match report_url {
                    Some(url) => format!("report it at {url}"),
                    None => "report it in the repository of the program that runs this hook."
                        .to_string(),
                };
                write!(
                    f,
                    "The merge check crashed, so the merge was blocked. This is a fault of the \
                     check, not of the command: {ending}"
                )?;
                match cause {
                    Some(cause) => write!(f, " Cause: {}", shown_cause(cause)),
                    None => write!(f, " The panic payload is not text, so it has no cause."),
                }
            }
        }
    }
}

impl std::error::Error for HookError {}

/// The cause for the agent: URLs and token-like words redacted, at most 200 characters.
fn shown_cause(cause: &str) -> String {
    let words: Vec<&str> = cause
        .split_whitespace()
        .map(|word| {
            let token_like = word.len() >= 20
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.=+/:".contains(c));
            if word.contains("://") {
                "[url]"
            } else if token_like {
                "[redacted]"
            } else {
                word
            }
        })
        .collect();
    words.join(" ").chars().take(200).collect()
}
