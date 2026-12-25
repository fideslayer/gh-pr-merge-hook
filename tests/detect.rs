use gh_pr_merge_hook::{HookError, Strategy, Via, detect};

#[test]
fn finds_every_variation() {
    for command in [
        "gh pr merge",
        "gh pr merge 5",
        "gh pr merge https://github.com/o/r/pull/5 --squash",
        "gh pr merge feature/x -m",
        "gh pr merge 5 --auto --squash",
        "gh pr merge 5 --admin -sd",
        "gh -R o/r pr merge 5",
        "gh pr -R o/r merge 5",
        "gh pr --repo=o/r merge 5",
        "GH_TOKEN=x gh pr merge 5",
        "/opt/homebrew/bin/gh pr merge 5",
        r"\gh pr merge 5",
        "\"gh\" 'pr' merge 5",
        "gh pr \\\n  merge 5",
        "cd /tmp/x && gh pr merge 5",
        "git push; gh pr merge 5",
        "gh pr checks 5 || gh pr merge 5",
        "echo ok | gh pr merge 5 --body-file -",
        "true\ngh pr merge 5",
        "(gh pr merge 5)",
        "out=$(gh pr merge 5 2>&1)",
        "echo `gh pr merge 5`",
        "if gh pr checks 5; then gh pr merge 5; fi",
        "for n in 1 2; do gh pr merge \"$n\" -s; done",
        "gh pr merge 5 > log 2>&1 &",
        "sudo -u bot gh pr merge 5",
        "env GH_REPO=o/r gh pr merge 5",
        "timeout 60 gh pr merge 5",
        "rtk gh pr merge 5",
        "rtk proxy gh pr merge 5",
        "echo 5 | xargs gh pr merge",
        "bash -c 'gh pr merge 5'",
        "sh -lc \"cd x && gh pr merge 5\"",
        "eval \"gh pr merge 5\"",
        "ssh host 'gh pr merge 5'",
        "ssh host gh pr merge 5",
        "bash <<EOF\ngh pr merge 5\nEOF",
        "bash <<< 'gh pr merge 5'",
        "echo 'gh pr merge 5' | bash",
        "printf 'gh pr merge 5' | sh",
        "nix-shell -p gh --run 'gh pr merge 5'",
        "nix develop -c gh pr merge 5",
        "flock /tmp/l gh pr merge 5",
        "caffeinate -i gh pr merge 5",
        "su bot -c 'gh pr merge 5'",
        "watch -n 5 'gh pr merge 5'",
        "cat <<EOF && gh pr merge 5\nbody\nEOF",
        "cat <<EOF\nbody\nEOF\ngh pr merge 5",
        "echo \"result: $(gh pr merge 5)\"",
        "gh api -X PUT repos/o/r/pulls/5/merge",
        "gh api --method=PUT /repos/o/r/pulls/5/merge -f merge_method=squash",
        "gh api -XPUT https://api.github.com/repos/o/r/pulls/5/merge",
        "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'",
        "gh api graphql -F query='mutation { enablePullRequestAutoMerge(input: {}) { clientMutationId } }'",
    ] {
        assert_eq!(detect(command).len(), 1, "missed: {command}");
    }
}

#[test]
fn ignores_commands_that_merge_nothing() {
    for command in [
        "gh pr view 5",
        "gh pr create --title 'merge'",
        "gh pr create --body 'then run gh pr merge 5'",
        "gh pr merge --help",
        "gh pr merge 5 -h",
        "gh pr merge 5 --disable-auto",
        "echo gh pr merge 5",
        "echo 'gh pr merge 5'",
        "git commit -m \"gh pr merge 5\"",
        "git merge main",
        "# gh pr merge 5",
        "ls # gh pr merge 5",
        "grep -r 'gh pr merge' .",
        "cat > notes <<'EOF'\ngh pr merge 5\nEOF",
        "gh pr comment 5 -b \"$(cat <<'EOF'\ngh pr merge 5\nEOF\n)\"",
        "command -v gh",
        "cat <<< 'gh pr merge 5'",
        "echo 'gh pr merge 5' | grep merge",
        "gh api repos/o/r/pulls/5/merge",
        "gh api -X PUT repos/o/r/pulls/5/update-branch",
        "gh api graphql -f query='query { viewer { login } }'",
        "gh issue list --search 'pr merge'",
    ] {
        assert!(detect(command).is_empty(), "false match: {command}");
    }
}

#[test]
fn reports_the_details() {
    let merges = detect("cd ~/w && gh pr merge 7 -sdR o/r --auto --admin -t 'gh pr merge'");
    let merge = &merges[0];
    assert_eq!(merge.via, Via::Cli);
    assert_eq!(merge.pr.as_deref(), Some("7"));
    assert_eq!(merge.repo.as_deref(), Some("o/r"));
    assert_eq!(merge.strategy, Some(Strategy::Squash));
    assert!(merge.auto && merge.admin && merge.delete_branch);
    assert_eq!(merge.cd.as_deref(), Some("~/w"));

    let merge = &detect("GH_REPO=a/b gh pr merge --rebase")[0];
    assert_eq!(merge.pr, None);
    assert_eq!(merge.repo.as_deref(), Some("a/b"));
    assert_eq!(merge.strategy, Some(Strategy::Rebase));

    let merge = &detect("gh api -X PUT repos/o/r/pulls/9/merge -f merge_method=merge")[0];
    assert_eq!(merge.via, Via::Rest);
    assert_eq!(merge.pr.as_deref(), Some("9"));
    assert_eq!(merge.repo.as_deref(), Some("o/r"));
    assert_eq!(merge.strategy, Some(Strategy::Merge));

    let prs: Vec<_> = detect("gh pr merge 1 && gh pr merge 2")
        .into_iter()
        .map(|m| m.pr.unwrap())
        .collect();
    assert_eq!(prs, ["1", "2"]);
}

#[test]
fn finds_the_cloud_session_auto_merge_route() {
    let found = detect("gh api -X PUT repos/o/r/pulls/5/ccr/auto_merge");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pr.as_deref(), Some("5"));
    assert!(found[0].auto);
    assert!(detect("gh api -X DELETE repos/o/r/pulls/5/ccr/auto_merge").is_empty());
}

#[test]
fn finds_a_rest_merge_with_a_query_string() {
    for route in [
        "merge?merge_method=squash",
        "merge?merge_method=squash#x",
        "ccr/auto_merge?x=1",
        "merge#x",
    ] {
        let found = detect(&format!("gh api -X PUT 'repos/o/r/pulls/5/{route}'"));
        assert_eq!(found.len(), 1, "{route}");
        assert_eq!(found[0].pr.as_deref(), Some("5"), "{route}");
        let squash = route.contains("merge_method=squash");
        assert_eq!(
            found[0].strategy,
            squash.then_some(Strategy::Squash),
            "{route}"
        );
    }
    // The fragment starts before the query, so GitHub receives no query at all.
    let found = detect("gh api -X PUT 'repos/o/r/pulls/5/merge#x?merge_method=squash'");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].strategy, None);
}

#[test]
fn says_what_happened_to_an_unreadable_event() {
    let merge = HookError::unreadable(
        br#"{"tool_name":"mcp__x__enable_pr_auto_merge""#,
        "eof".into(),
    );
    assert!(merge.blocks());
    assert!(merge.to_string().contains("blocked unchecked"), "{merge}");
    let other = HookError::unreadable(b"ls", "eof".into());
    assert!(!other.blocks());
    assert!(other.to_string().contains("allowed unchecked"), "{other}");
    assert!(HookError::Respond("closed".into()).blocks());
}
