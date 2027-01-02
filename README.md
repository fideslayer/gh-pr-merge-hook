# gh-pr-merge-hook

Call a Rust function when an AI coding agent is about to merge a GitHub pull
request. [polyhook](https://github.com/polyhook/polyhook) reads and answers the
agent hook. This library is tested end to end with Claude Code only.

The library only detects the merge. Your function decides what happens.

## Use

```toml
[dependencies]
gh-pr-merge-hook = { git = "https://github.com/fideslayer/gh-pr-merge-hook", tag = "v0.3.0" }
```

```rust
use gh_pr_merge_hook::{HookResponse, run};

fn main() -> std::process::ExitCode {
    run(|merge, _event| {
        HookResponse::block(&format!("No verification for {:?} yet.", merge.pr))
    })
}
```

Register the binary as a pre-tool hook for shell commands and MCP tools. For
Claude Code, in `settings.json`:

Claude Code matches `matcher` as a regex against the tool name. MCP tools are
named `mcp__<server>__<tool>`, so the matcher must allow the server part:

- `Bash|mcp__.*(merge_pull_request|enable_pr_auto_merge)`: any server.
- `Bash|mcp__github__(merge_pull_request|enable_pr_auto_merge)`: one server only.

Upgrading from an older version? Update your matcher: one without
`enable_pr_auto_merge` never runs the hook for that tool.

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash|mcp__.*(merge_pull_request|enable_pr_auto_merge)", "hooks": [{ "type": "command", "command": "/path/to/your-hook" }] }
    ]
  }
}
```

## What counts as a merge

- `gh pr merge` with any selector and any flags.
- `gh api -X PUT repos/{owner}/{repo}/pulls/{number}/merge`.
- `gh api -X PUT repos/{owner}/{repo}/pulls/{number}/ccr/auto_merge`, the
  auto-merge route of Claude Code cloud sessions.
- `gh api graphql` with `mergePullRequest` or `enablePullRequestAutoMerge`.
- An MCP tool whose name starts with `mcp__` and ends with `merge_pull_request`
  or `enable_pr_auto_merge`.
  It reads `owner`, `repo` and `pull_number` or `pullNumber` from its input.
  A missing or invalid value is `None` in the `Merge`, and your function still
  runs. Only digits count as a pull number.
- The same inside chains, pipes, substitutions, `bash -c`, `eval`, `ssh`, shell
  heredocs and herestrings, text piped to a shell, and prefixes such as `sudo`,
  `env`, `timeout`, `xargs`, `nix-shell` and `rtk`.

`--help`, `--disable-auto`, quoted text, comments and data heredocs do not count.

## Behaviour

- No merge in the event, or your function approves: the hook writes nothing for
  Claude Code, Codex, Pi and dsh, so the agent's own permission prompt stays.
- Several merges in one command: your function runs for each. The first block wins.
- Your function panics: the merge is blocked. `run_with_report` names your repository's issue URL in that message; `run` names the program's repository instead.
- A Bash event whose `command` is neither a string nor an array of strings:
  blocked unchecked, with a message that says so. An array is checked as its
  words, each quoted.

## Limits

This is a guardrail for cooperative agents, not a security boundary.

- Cursor shell events are not recognized yet, so merges pass
  ([polyhook#44](https://github.com/polyhook/polyhook/issues/44)).
- A command that hides `gh` is not seen: a variable, an alias, a `gh` extension,
  a script file, `curl`, or a GraphQL query read from a file.
- Agents let a command run when a hook times out. Keep your function faster than
  the agent's hook timeout.

Enforce rules that must hold with GitHub branch protection.

## License

[FSL-1.1-ALv2](LICENSE.md): source available. You can use it for any purpose
except a competing product. Each release becomes Apache-2.0 after two years.
