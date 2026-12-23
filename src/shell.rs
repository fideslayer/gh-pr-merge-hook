//! Finds every `gh` invocation in a shell script.

use tree_sitter::{Node, Parser};

pub(crate) struct GhCall {
    /// Arguments after `gh`, unquoted.
    pub args: Vec<String>,
    /// Inline `GH_REPO=` assignment.
    pub env_repo: Option<String>,
    /// Target of the last `cd` before this call.
    pub cd: Option<String>,
}

const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "ksh"];
/// Programs that run the command given in their arguments.
const WRAPPERS: [&str; 21] = [
    "caffeinate",
    "command",
    "doas",
    "env",
    "exec",
    "find",
    "flock",
    "nice",
    "nix",
    "nix-shell",
    "nohup",
    "rtk",
    "setsid",
    "ssh",
    "stdbuf",
    "su",
    "sudo",
    "time",
    "timeout",
    "watch",
    "xargs",
];
/// Wrappers that also take a whole script as one quoted argument.
const SCRIPT_TAKERS: [&str; 6] = ["flock", "nix", "nix-shell", "ssh", "su", "watch"];

/// `None` when the script cannot be parsed, so its `gh` calls are unknown.
pub(crate) fn gh_calls(script: &str) -> Option<Vec<GhCall>> {
    let mut calls = Vec::new();
    scan(script, &mut None, &mut calls)?;
    Some(calls)
}

fn scan(script: &str, cd: &mut Option<String>, calls: &mut Vec<GhCall>) -> Option<()> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("bundled bash grammar matches tree-sitter");
    let tree = parser.parse(script, None)?;
    // An explicit stack: a long `a && b && ...` chain nests deeply.
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "command" => command(node, script, cd, calls)?,
            "heredoc_body" if feeds_shell(node.parent(), script) => {
                scan(&script[node.byte_range()], cd, calls)?
            }
            "herestring_redirect" if feeds_shell(Some(node), script) => {
                if let Some(text) = node.named_child(0) {
                    scan(&unquote(text, script), cd, calls)?
                }
            }
            "pipeline" => piped_script(node, script, cd, calls)?,
            _ => {}
        }
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    Some(())
}

fn unquote(node: Node, script: &str) -> String {
    let text = &script[node.byte_range()];
    shlex::split(text).map_or_else(|| text.to_owned(), |parts| parts.join(" "))
}

fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// True when `redirect` is the input of a shell, as in `bash <<EOF`. Any other
/// heredoc or herestring is only text.
fn feeds_shell(redirect: Option<Node>, script: &str) -> bool {
    redirect
        .and_then(|redirect| redirect.parent())
        .and_then(|parent| match parent.kind() {
            "command" => Some(parent),
            _ => parent.child_by_field_name("body"),
        })
        .is_some_and(|command| is_shell(command, script))
}

fn is_shell(command: Node, script: &str) -> bool {
    command
        .child_by_field_name("name")
        .is_some_and(|name| SHELLS.contains(&basename(&unquote(name, script))))
}

/// `echo 'gh pr merge 5' | bash`: the text that `echo` or `printf` pipes into
/// a shell is a script.
fn piped_script(
    node: Node,
    script: &str,
    cd: &mut Option<String>,
    calls: &mut Vec<GhCall>,
) -> Option<()> {
    let mut cursor = node.walk();
    let stages: Vec<Node> = node.named_children(&mut cursor).collect();
    for pair in stages.windows(2) {
        let [source, sink] = pair else { continue };
        let Some(name) = source.child_by_field_name("name") else {
            continue;
        };
        if ["echo", "printf"].contains(&basename(&unquote(name, script))) && is_shell(*sink, script)
        {
            let mut cursor = source.walk();
            for argument in source.children_by_field_name("argument", &mut cursor) {
                scan(&unquote(argument, script), cd, calls)?;
            }
        }
    }
    Some(())
}

fn command(
    node: Node,
    script: &str,
    cd: &mut Option<String>,
    calls: &mut Vec<GhCall>,
) -> Option<()> {
    let mut cursor = node.walk();
    let mut words = Vec::new();
    let mut env_repo = None;
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "variable_assignment" => {
                if let Some(repo) = unquote(child, script).strip_prefix("GH_REPO=") {
                    env_repo = Some(repo.to_owned());
                }
            }
            "file_redirect" | "herestring_redirect" => {}
            _ => words.push(unquote(child, script)),
        }
    }
    run_words(&words, env_repo, cd, calls)
}

fn run_words(
    words: &[String],
    env_repo: Option<String>,
    cd: &mut Option<String>,
    calls: &mut Vec<GhCall>,
) -> Option<()> {
    let Some((first, rest)) = words.split_first() else {
        return Some(());
    };
    let name = basename(first);
    if name == "gh" {
        calls.push(GhCall {
            args: rest.to_vec(),
            env_repo,
            cd: cd.clone(),
        });
    } else if name == "cd" {
        // shortcut: `cd` is followed in text order and ignores subshell scope;
        // track scopes if a callback resolves the wrong repository.
        *cd = rest.last().cloned();
    } else if name == "eval" {
        scan(&rest.join(" "), cd, calls)?;
    } else if SHELLS.contains(&name) {
        let flag = rest
            .iter()
            .position(|w| w.starts_with('-') && !w.starts_with("--") && w.ends_with('c'));
        if let Some(inner) = flag.and_then(|i| rest.get(i + 1)) {
            scan(inner, cd, calls)?;
        }
    } else if WRAPPERS.contains(&name) {
        if SCRIPT_TAKERS.contains(&name) {
            for quoted in rest.iter().filter(|w| w.contains(' ')) {
                scan(quoted, cd, calls)?;
            }
        }
        let inner = rest.iter().position(|w| {
            let n = basename(w);
            n == "gh" || n == "eval" || SHELLS.contains(&n)
        });
        if let Some(i) = inner {
            let env_repo = rest[..i]
                .iter()
                .find_map(|w| w.strip_prefix("GH_REPO=").map(str::to_owned))
                .or(env_repo);
            run_words(&rest[i..], env_repo, cd, calls)?;
        }
    }
    Some(())
}
