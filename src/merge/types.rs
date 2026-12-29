/// How the merge is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// `gh pr merge`
    Cli,
    /// `gh api -X PUT repos/{owner}/{repo}/pulls/{number}/merge` or `.../ccr/auto_merge`
    Rest,
    /// `gh api graphql` with `mergePullRequest` or `enablePullRequestAutoMerge`
    GraphQl,
    /// An MCP tool named `mcp__*merge_pull_request` or `mcp__*enable_pr_auto_merge` with `owner`, `repo` and `pull_number`
    Mcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Merge,
    Squash,
    Rebase,
}

impl Strategy {
    /// The strategy GitHub names `merge`, `squash` or `rebase`, in any case.
    pub(super) fn from_method(method: &str) -> Option<Self> {
        match method.to_ascii_lowercase().as_str() {
            "merge" => Some(Self::Merge),
            "squash" => Some(Self::Squash),
            "rebase" => Some(Self::Rebase),
            _ => None,
        }
    }
}

/// One pull request merge that a command is about to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub via: Via,
    /// Number, URL or branch as written. `None` means the current branch, or
    /// for GraphQL that the id is inside the query.
    pub pr: Option<String>,
    /// From `-R`, `--repo`, `GH_REPO=` or the API path. `None` means the
    /// repository of the working directory.
    pub repo: Option<String>,
    pub strategy: Option<Strategy>,
    /// Merges later, when the requirements are met.
    pub auto: bool,
    /// Bypasses branch protection.
    pub admin: bool,
    pub delete_branch: bool,
    /// Directory the command changes to before the merge, if it does.
    pub cd: Option<String>,
    /// Every argument after `gh`.
    pub args: Vec<String>,
}
