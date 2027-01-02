use super::flags::Flags;
use super::route;
use super::types::{Merge, Strategy, Via};
use crate::shell::GhCall;

pub(super) fn api(call: GhCall) -> Option<Merge> {
    let flags = Flags::parse(
        &call.args,
        &[
            "X",
            "method",
            "f",
            "raw-field",
            "F",
            "field",
            "H",
            "header",
            "input",
            "q",
            "jq",
            "t",
            "template",
            "hostname",
            "p",
            "preview",
            "cache",
        ],
    );
    let [api, endpoint, ..] = flags.positional.as_slice() else {
        return None;
    };
    if api != "api" || flags.has(&["help", "h"]) {
        return None;
    }
    let fields: Vec<&str> = flags.values(&["f", "raw-field", "F", "field"]).collect();
    let path = endpoint
        .strip_prefix("https://api.github.com/")
        .unwrap_or(endpoint)
        .trim_start_matches('/');

    let (via, pr, repo, auto) = if path == "graphql" {
        let auto = route::graphql(&fields)?;
        (Via::GraphQl, None, None, auto)
    } else {
        let (repo, number, auto) = route::rest(path)?;
        // Only PUT merges. GET asks whether the pull request is merged.
        let put = flags
            .values(&["X", "method"])
            .any(|m| m.eq_ignore_ascii_case("put"));
        if !put {
            return None;
        }
        (Via::Rest, Some(number), Some(repo), auto)
    };
    // The fragment is never sent, so it must not stay in the query value.
    let without_fragment = endpoint.split('#').next().unwrap_or(endpoint);
    let query = without_fragment
        .split_once('?')
        .map_or("", |(_, query)| query);
    let strategy = fields
        .iter()
        .copied()
        .chain(query.split('&'))
        .find_map(|f| f.strip_prefix("merge_method="))
        .and_then(Strategy::from_method);
    Some(Merge {
        via,
        pr,
        repo,
        strategy,
        auto,
        admin: false,
        delete_branch: false,
        cd: call.cd,
        args: call.args,
    })
}
