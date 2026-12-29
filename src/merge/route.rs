/// Does this GraphQL body merge, or enable auto-merge? `None` means it does
/// neither. `Some(true)` is auto-merge.
pub(super) fn graphql(fields: &[&str]) -> Option<bool> {
    let auto = fields
        .iter()
        .any(|f| f.contains("enablePullRequestAutoMerge"));
    (auto || fields.iter().any(|f| f.contains("mergePullRequest"))).then_some(auto)
}

/// The repository, number and auto flag of a REST merge route. `None` means
/// the path is no merge route.
pub(super) fn rest(path: &str) -> Option<(String, String, bool)> {
    // GitHub takes a query string on these routes, so it is not part of the path.
    let route = path.split(['?', '#']).next().unwrap_or(path);
    let parts: Vec<&str> = route.split('/').collect();
    let (owner, repo, number, auto) = match parts.as_slice() {
        ["repos", owner, repo, "pulls", number, "merge"] => (owner, repo, number, false),
        // Claude Code cloud sessions turn on auto-merge with this route.
        ["repos", owner, repo, "pulls", number, "ccr", "auto_merge"] => (owner, repo, number, true),
        _ => return None,
    };
    Some((format!("{owner}/{repo}"), (*number).to_owned(), auto))
}
