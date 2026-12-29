use tree_sitter::Node;

use super::GhCall;
use super::scan;
use super::wrappers::SHELLS;

pub(super) fn unquote(node: Node, script: &str) -> String {
    let text = text(node, script);
    shlex::split(text).map_or_else(|| text.to_owned(), |parts| parts.join(" "))
}

/// The source of `node`, which was parsed from `script`.
pub(super) fn text<'a>(node: Node, script: &'a str) -> &'a str {
    node.utf8_text(script.as_bytes()).unwrap_or_default()
}

pub(super) fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// True when `redirect` is the input of a shell, as in `bash <<EOF`. Any other
/// heredoc or herestring is only text.
pub(super) fn feeds_shell(redirect: Option<Node>, script: &str) -> bool {
    redirect
        .and_then(|redirect| redirect.parent())
        .and_then(|parent| match parent.kind() {
            "command" => Some(parent),
            _ => parent.child_by_field_name("body"),
        })
        .is_some_and(|command| is_shell(command, script))
}

pub(super) fn is_shell(command: Node, script: &str) -> bool {
    command
        .child_by_field_name("name")
        .is_some_and(|name| SHELLS.contains(&basename(&unquote(name, script))))
}

/// `echo 'gh pr merge 5' | bash`: the text that `echo` or `printf` pipes into
/// a shell is a script.
pub(super) fn piped_script(
    node: Node,
    script: &str,
    cd: &mut Option<String>,
    calls: &mut Vec<GhCall>,
) {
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
                scan(&unquote(argument, script), cd, calls);
            }
        }
    }
}
