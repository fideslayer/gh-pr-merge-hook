use super::types::{Merge, Strategy, Via};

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
