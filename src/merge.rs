//! Decides whether one `gh` invocation merges a pull request.

use crate::shell::GhCall;

mod api;
mod flags;
mod mcp;
mod route;
mod types;

use api::api;
use flags::Flags;
pub(crate) use mcp::{is_mcp_merge, mcp, mentions_mcp_merge};
pub use types::{Merge, Strategy, Via};

pub(crate) fn parse(call: GhCall) -> Option<Merge> {
    let head = Flags::parse(&call.args, &["R", "repo"]).positional;
    match head.first()?.as_str() {
        "pr" => cli(call),
        _ if call.args.iter().any(|a| a == "api") => api(call),
        _ => None,
    }
}

fn cli(call: GhCall) -> Option<Merge> {
    let flags = Flags::parse(
        &call.args,
        &[
            "R",
            "repo",
            "b",
            "body",
            "F",
            "body-file",
            "t",
            "subject",
            "A",
            "author-email",
            "match-head-commit",
        ],
    );
    let [pr, merge, rest @ ..] = flags.positional.as_slice() else {
        return None;
    };
    // `--help` and `--disable-auto` merge nothing.
    if pr != "pr" || merge != "merge" || flags.has(&["help", "h", "disable-auto"]) {
        return None;
    }
    let strategy = if flags.has(&["s", "squash"]) {
        Some(Strategy::Squash)
    } else if flags.has(&["r", "rebase"]) {
        Some(Strategy::Rebase)
    } else if flags.has(&["m", "merge"]) {
        Some(Strategy::Merge)
    } else {
        None
    };
    Some(Merge {
        via: Via::Cli,
        pr: rest.first().cloned(),
        repo: flags
            .values(&["R", "repo"])
            .last()
            .map(str::to_owned)
            .or(call.env_repo),
        strategy,
        auto: flags.has(&["auto"]),
        admin: flags.has(&["admin"]),
        delete_branch: flags.has(&["d", "delete-branch"]),
        cd: call.cd,
        args: call.args,
    })
}
