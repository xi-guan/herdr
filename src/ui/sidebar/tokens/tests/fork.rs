use super::*;

#[test]
fn nested_agent_rows_drop_workspace_and_merge_its_row_forward() {
    let config = AgentsSidebarConfig::default();
    let entry = entry();

    assert_eq!(
        nested_agent_rows(
            &config,
            context(&entry),
            "working",
            NestedContext {
                branch: None,
                space_label: None
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
        ]]
    );
}

/// the title shares the name's row so a nested agent costs one line
#[test]
fn nested_agent_rows_put_the_terminal_title_on_the_agent_row() {
    let mut entry = entry();
    entry.terminal_title_stripped = Some("reviewing the sidebar".into());

    assert_eq!(
        nested_agent_rows(
            &branch_rows(),
            context(&entry),
            "working",
            NestedContext {
                branch: None,
                space_label: None
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
            ResolvedToken::unstyled(ResolvedTokenKind::TerminalTitle(
                "reviewing the sidebar".into()
            )),
        ]]
    );
}

/// an untitled agent's default title names only itself and the space the row hangs under
#[test]
fn nested_agent_rows_drop_a_title_that_only_repeats_the_agent_and_space() {
    let mut entry = entry();
    let parent = NestedContext {
        branch: None,
        space_label: Some("dcsp-readonly"),
    };
    let titles = |rows: Vec<Vec<ResolvedToken>>| {
        rows.into_iter()
            .flatten()
            .filter(|token| matches!(token.kind, ResolvedTokenKind::TerminalTitle(_)))
            .count()
    };

    for title in ["π - dcsp-readonly", "pi: dcsp-readonly", "dcsp-readonly"] {
        entry.terminal_title_stripped = Some(title.into());
        let rows = nested_agent_rows(&branch_rows(), context(&entry), "idle", parent);
        assert_eq!(titles(rows), 0, "{title}");
    }
    for title in ["π - pipeline", "fix dcsp-readonly"] {
        entry.terminal_title_stripped = Some(title.into());
        let rows = nested_agent_rows(&branch_rows(), context(&entry), "idle", parent);
        assert_eq!(titles(rows), 1, "{title}");
    }
}

#[test]
fn nested_agent_rows_keep_the_tab_label_that_shared_the_workspace_row() {
    let mut entry = entry();
    entry.tab = Some("1".into());

    assert_eq!(
        nested_agent_rows(
            &AgentsSidebarConfig::default(),
            context(&entry),
            "working",
            NestedContext {
                branch: None,
                space_label: None
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Tab("1".into())),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
        ]]
    );
}

#[test]
fn nested_agent_rows_drop_a_tab_named_after_the_parent_branch() {
    let mut entry = entry();
    entry.tab = Some("release".into());

    assert_eq!(
        nested_agent_rows(
            &branch_rows(),
            context(&entry),
            "working",
            NestedContext {
                branch: Some("release"),
                space_label: None,
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
            ResolvedToken::unstyled(ResolvedTokenKind::Branch("release".into())),
        ]]
    );
}

#[test]
fn nested_agent_rows_keep_a_tab_that_differs_from_the_parent_branch() {
    let mut entry = entry();
    entry.tab = Some("review".into());

    assert_eq!(
        nested_agent_rows(
            &branch_rows(),
            context(&entry),
            "working",
            NestedContext {
                branch: Some("release"),
                space_label: None,
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Tab("review".into())),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
            ResolvedToken::unstyled(ResolvedTokenKind::Branch("release".into())),
        ]]
    );
}

/// the default branch is the absence of news, so the title takes those columns instead
#[test]
fn nested_agent_rows_drop_a_branch_nobody_needs_told_about() {
    let entry = entry();
    for branch in ["main", "master"] {
        assert_eq!(
            nested_agent_rows(
                &AgentsSidebarConfig::default(),
                context(&entry),
                "working",
                NestedContext {
                    branch: Some(branch),
                    space_label: None,
                }
            ),
            vec![vec![
                ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
                ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
            ]],
            "{branch}"
        );
    }
}

#[test]
fn flat_agent_rows_keep_a_tab_named_after_the_branch() {
    let mut entry = entry();
    entry.tab = Some("main".into());

    let rows = local_agent_rows(&AgentsSidebarConfig::default(), context(&entry), "working");

    assert!(
        rows[0].contains(&ResolvedToken::unstyled(ResolvedTokenKind::Tab(
            "main".into()
        )))
    );
}

#[test]
fn nested_agent_rows_drop_a_row_that_only_held_the_workspace() {
    let config = AgentsSidebarConfig {
        rows: vec![
            vec![AgentSidebarToken::Workspace],
            vec![AgentSidebarToken::StateIcon, AgentSidebarToken::Agent],
        ],
        ..Default::default()
    };
    let entry = entry();

    assert_eq!(
        nested_agent_rows(
            &config,
            context(&entry),
            "working",
            NestedContext {
                branch: None,
                space_label: None
            }
        ),
        vec![vec![
            ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
            ResolvedToken::unstyled(ResolvedTokenKind::Agent("π".into())),
        ]]
    );
}

#[test]
fn flat_agent_rows_still_render_the_workspace() {
    let entry = entry();
    assert_eq!(
        local_agent_rows(&AgentsSidebarConfig::default(), context(&entry), "working"),
        vec![
            vec![
                ResolvedToken::unstyled(ResolvedTokenKind::StateIcon),
                ResolvedToken::unstyled(ResolvedTokenKind::Workspace("repo".into())),
            ],
            vec![ResolvedToken::unstyled(ResolvedTokenKind::Agent(
                "π".into()
            ))],
        ]
    );
}

/// only the drawn name shortens: the shared rows other machines use keep it whole
#[test]
fn local_and_nested_rows_call_claude_and_codex_by_their_initials() {
    let mut entry = entry();
    for (full, short) in [
        ("claude", "cc"),
        ("codex", "cx"),
        ("pi", "π"),
        ("droid", "droid"),
    ] {
        entry.agent_label = Some(full.into());
        let config = AgentsSidebarConfig {
            rows: vec![vec![AgentSidebarToken::Agent]],
            ..Default::default()
        };
        let nested = NestedContext {
            branch: None,
            space_label: None,
        };
        let agent = |rows: Vec<Vec<ResolvedToken>>| rows[0][0].kind.clone();
        assert_eq!(
            agent(local_agent_rows(&config, context(&entry), "working")),
            ResolvedTokenKind::Agent(short.into())
        );
        assert_eq!(
            agent(nested_agent_rows(
                &config,
                context(&entry),
                "working",
                nested
            )),
            ResolvedTokenKind::Agent(short.into())
        );
        assert_eq!(
            agent(agent_rows(&config, context(&entry), "working")),
            ResolvedTokenKind::Agent(full.into())
        );
    }
}
