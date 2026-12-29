//! Finds every `gh` invocation in a shell script.

use tree_sitter::{Node, Parser};

mod command;
mod words;
mod wrappers;

use command::command;
use words::{feeds_shell, piped_script, text, unquote};

pub(crate) struct GhCall {
    /// Arguments after `gh`, unquoted.
    pub args: Vec<String>,
    /// Inline `GH_REPO=` assignment.
    pub env_repo: Option<String>,
    /// Target of the last `cd` before this call.
    pub cd: Option<String>,
}

pub(crate) fn gh_calls(script: &str) -> Vec<GhCall> {
    let mut calls = Vec::new();
    scan(script, &mut None, &mut calls);
    calls
}

fn scan(script: &str, cd: &mut Option<String>, calls: &mut Vec<GhCall>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("bundled bash grammar matches tree-sitter");
    let Some(tree) = parser.parse(script, None) else {
        return;
    };
    // An explicit stack: a long `a && b && ...` chain nests deeply.
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "command" => command(node, script, cd, calls),
            "heredoc_body" if feeds_shell(node.parent(), script) => {
                scan(text(node, script), cd, calls)
            }
            "herestring_redirect" if feeds_shell(Some(node), script) => {
                if let Some(text) = node.named_child(0) {
                    scan(&unquote(text, script), cd, calls)
                }
            }
            "pipeline" => piped_script(node, script, cd, calls),
            _ => {}
        }
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
}
