use super::*;

#[test]
fn snapshot_lists_hidden_workspaces_apart_from_the_open_ones() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = crate::app::App::new(
        &crate::config::Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );
    app.state.workspaces = vec![crate::workspace::Workspace::test_new("open")];
    app.state.active = Some(0);
    app.state.ensure_test_terminals();
    assert!(snapshot(&app, "boot", 7, None, None)
        .hidden_workspaces
        .is_empty());

    app.state.hidden_spaces = vec![
        crate::app::state::HiddenSpace::new("w9".into(), Some("away".into()), "/repo/away".into()),
        crate::app::state::HiddenSpace::new("w4".into(), None, "/repo/auto".into()),
    ];
    let first = snapshot(&app, "boot", 7, None, None);

    assert_eq!(
        first.hidden_workspaces,
        vec![
            protocol::ClientShellHiddenWorkspace {
                workspace_id: "w9".into(),
                label: "away".into(),
                cwd: "/repo/away".into(),
            },
            protocol::ClientShellHiddenWorkspace {
                workspace_id: "w4".into(),
                label: "auto".into(),
                cwd: "/repo/auto".into(),
            },
        ]
    );
    assert_eq!(first.workspaces.len(), 1);
    assert!(first
        .workspaces
        .iter()
        .all(|workspace| workspace.workspace_id != "w9" && workspace.workspace_id != "w4"));
    assert_eq!(snapshot(&app, "boot", 7, None, None), first);
}

#[test]
fn snapshot_carries_the_folder_each_workspace_is_named_after() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = crate::app::App::new(
        &crate::config::Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );
    let mut workspace = crate::workspace::Workspace::test_new("open");
    workspace.cached_identity_cwd = "/repo/open".into();
    app.state.workspaces = vec![workspace];
    app.state.active = Some(0);
    app.state.ensure_test_terminals();

    let shell = snapshot(&app, "boot", 7, None, None);

    assert_eq!(
        shell.workspaces[0].identity_cwd.as_deref(),
        Some("/repo/open")
    );
}

// a snapshot that moved on its own would be resent to every client on every frame
#[test]
fn snapshot_projects_stored_claude_usage_and_holds_still() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = crate::app::App::new(
        &crate::config::Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );
    assert_eq!(snapshot(&app, "boot", 7, None, None).claude_usage, None);

    app.state.claude_seven_day_tokens = Some(31_000_000);
    let tokens_only = snapshot(&app, "boot", 7, None, None);
    assert_eq!(
        tokens_only.claude_usage,
        Some(protocol::ClientShellClaudeUsage {
            windows: Vec::new(),
            seven_day_tokens: Some(31_000_000),
        })
    );

    app.state.claude_usage = Some(crate::usage::ClaudeUsage {
        windows: vec![crate::usage::UsageWindow {
            label: "five_hour".into(),
            percent: 3,
            resets_at: Some(1_785_588_600),
        }],
    });
    let first = snapshot(&app, "boot", 7, None, None);
    assert_eq!(
        first
            .claude_usage
            .as_ref()
            .map(|usage| usage.windows.clone()),
        Some(vec![protocol::ClientShellUsageWindow {
            label: "five_hour".into(),
            percent: 3,
            resets_at: Some(1_785_588_600),
        }])
    );
    assert_eq!(snapshot(&app, "boot", 7, None, None), first);
}
