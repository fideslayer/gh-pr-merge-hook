//! A hook binary that blocks every merge and says what it saw.

use gh_pr_merge_hook::{HookResponse, run};

fn main() -> std::process::ExitCode {
    run(|merge, _| {
        HookResponse::block(&format!(
            "gh-pr-merge-hook saw a merge: pr={:?} repo={:?}",
            merge.pr, merge.repo
        ))
    })
}
