use tree_sitter::Node;

use super::GhCall;
use super::scan;
use super::words::{basename, unquote};
use super::wrappers::{SCRIPT_TAKERS, SHELLS, WRAPPERS};

pub(super) fn command(node: Node, script: &str, cd: &mut Option<String>, calls: &mut Vec<GhCall>) {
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
    run_words(&words, env_repo, cd, calls);
}

fn run_words(
    words: &[String],
    env_repo: Option<String>,
    cd: &mut Option<String>,
    calls: &mut Vec<GhCall>,
) {
    let Some((first, rest)) = words.split_first() else {
        return;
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
        scan(&rest.join(" "), cd, calls);
    } else if SHELLS.contains(&name) {
        let flag = rest
            .iter()
            .position(|w| w.starts_with('-') && !w.starts_with("--") && w.ends_with('c'));
        if let Some(inner) = flag.and_then(|i| rest.get(i + 1)) {
            scan(inner, cd, calls);
        }
    } else if WRAPPERS.contains(&name) {
        if SCRIPT_TAKERS.contains(&name) {
            for quoted in rest.iter().filter(|w| w.contains(' ')) {
                scan(quoted, cd, calls);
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
            run_words(&rest[i..], env_repo, cd, calls);
        }
    }
}
