//! Decides whether one `gh` invocation merges a pull request.

use crate::shell::GhCall;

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
    fn from_method(method: &str) -> Option<Self> {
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

struct Flags {
    positional: Vec<String>,
    /// Long name or short letter, with its value when it takes one.
    set: Vec<(String, String)>,
}

impl Flags {
    fn parse(args: &[String], takes_value: &[&str]) -> Self {
        let mut flags = Flags {
            positional: Vec::new(),
            set: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                flags.positional.extend(args.cloned());
                break;
            } else if let Some(long) = arg.strip_prefix("--") {
                let (name, value) = match long.split_once('=') {
                    Some((name, value)) => (name, value.to_owned()),
                    None if takes_value.contains(&long) => {
                        (long, args.next().cloned().unwrap_or_default())
                    }
                    None => (long, String::new()),
                };
                flags.set.push((name.to_owned(), value));
            } else if arg.len() > 1 && arg.starts_with('-') {
                // A cluster such as `-sd` or `-sRowner/repo`.
                for (i, letter) in arg.char_indices().skip(1) {
                    let name = letter.to_string();
                    if takes_value.contains(&name.as_str()) {
                        let attached = arg.get(i + letter.len_utf8()..).unwrap_or_default();
                        let value = if attached.is_empty() {
                            args.next().cloned().unwrap_or_default()
                        } else {
                            attached.strip_prefix('=').unwrap_or(attached).to_owned()
                        };
                        flags.set.push((name, value));
                        break;
                    }
                    flags.set.push((name, String::new()));
                }
            } else {
                flags.positional.push(arg.clone());
            }
        }
        flags
    }

    fn has(&self, names: &[&str]) -> bool {
        self.set
            .iter()
            .any(|(n, v)| names.contains(&n.as_str()) && v != "false")
    }

    fn values<'a>(&'a self, names: &'a [&str]) -> impl Iterator<Item = &'a str> {
        self.set
            .iter()
            .filter(|(n, _)| names.contains(&n.as_str()))
            .map(|(_, v)| v.as_str())
    }
}

pub(crate) fn parse(call: GhCall) -> Option<Merge> {
    let head = Flags::parse(&call.args, &["R", "repo"]).positional;
    match head.first()?.as_str() {
        "pr" => cli(call),
        _ if call.args.iter().any(|a| a == "api") => api(call),
        _ => None,
    }
}

/// The MCP tools that merge, without their `mcp__<server>__` prefix.
const MCP_MERGE_TOOLS: [&str; 2] = ["merge_pull_request", "enable_pr_auto_merge"];

/// Is this MCP tool one that merges, now or later?
pub(crate) fn is_mcp_merge(tool: &str) -> bool {
    tool.starts_with("mcp__") && MCP_MERGE_TOOLS.iter().any(|name| tool.ends_with(name))
}

/// Can this text, which is not a readable event, name an MCP merge tool?
pub(crate) fn mentions_mcp_merge(text: &str) -> bool {
    text.contains("mcp__") && MCP_MERGE_TOOLS.iter().any(|name| text.contains(name))
}

/// The merge an MCP tool call makes. `input` is the tool's arguments. Fields
/// that are missing or invalid are `None`, so the merge is still reported.
pub(crate) fn mcp(input: &serde_json::Map<String, serde_json::Value>) -> Merge {
    let text = |keys: &[&str]| {
        keys.iter().find_map(|key| match input.get(*key)? {
            serde_json::Value::String(s) => Some(s.clone()),
            _ => None,
        })
    };
    let number = |keys: &[&str]| {
        keys.iter().find_map(|key| match input.get(*key)? {
            serde_json::Value::Number(n) => n.as_u64().map(|n| n.to_string()),
            serde_json::Value::String(s) => {
                (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.clone())
            }
            _ => None,
        })
    };
    let owner = text(&["owner"]);
    let repo = text(&["repo"]);
    Merge {
        via: Via::Mcp,
        pr: number(&["pull_number", "pullNumber"]),
        repo: owner
            .zip(repo)
            .map(|(owner, repo)| format!("{owner}/{repo}")),
        strategy: text(&["merge_method", "mergeMethod"]).and_then(|m| Strategy::from_method(&m)),
        auto: false,
        admin: false,
        delete_branch: false,
        cd: None,
        args: Vec::new(),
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

fn api(call: GhCall) -> Option<Merge> {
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
        let auto = fields
            .iter()
            .any(|f| f.contains("enablePullRequestAutoMerge"));
        if !auto && !fields.iter().any(|f| f.contains("mergePullRequest")) {
            return None;
        }
        (Via::GraphQl, None, None, auto)
    } else {
        // GitHub takes a query string on these routes, so it is not part of the path.
        let route = path.split(['?', '#']).next().unwrap_or(path);
        let parts: Vec<&str> = route.split('/').collect();
        let (owner, repo, number, auto) = match parts.as_slice() {
            ["repos", owner, repo, "pulls", number, "merge"] => (owner, repo, number, false),
            // Claude Code cloud sessions turn on auto-merge with this route.
            ["repos", owner, repo, "pulls", number, "ccr", "auto_merge"] => {
                (owner, repo, number, true)
            }
            _ => return None,
        };
        // Only PUT merges. GET asks whether the pull request is merged.
        let put = flags
            .values(&["X", "method"])
            .any(|m| m.eq_ignore_ascii_case("put"));
        if !put {
            return None;
        }
        let repo = format!("{owner}/{repo}");
        (Via::Rest, Some((*number).to_owned()), Some(repo), auto)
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
