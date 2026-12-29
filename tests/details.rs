use gh_pr_merge_hook::{HookError, Strategy, Via, detect};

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
