use super::*;

// the TUI asks for a space through this handler like any other client, so the
// second column has to survive the request instead of living inside creation
#[tokio::test]
async fn workspace_create_opens_two_columns_when_the_request_asks_for_them() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let mut app = app_for_create_tests();

    app.handle_workspace_create(
        "req".into(),
        WorkspaceCreateParams {
            source_workspace_id: None,
            cwd: Some(std::env::temp_dir().display().to_string()),
            focus: true,
            label: None,
            env: Default::default(),
            second_column: true,
        },
    );

    let rects = created_pane_rects(&app);
    assert_eq!(rects.len(), 2);
    // side by side, which is the seam a centered sidebar needs
    assert_eq!(rects[0].y, rects[1].y);
    assert_ne!(rects[0].x, rects[1].x);
    shutdown_test_runtimes(&mut app);
}

fn two_column_space(reserved_columns: u16) -> (App, crate::layout::PaneId, crate::layout::PaneId) {
    let mut app = app_for_create_tests();
    app.state.view.reserved_columns = reserved_columns;
    app.handle_workspace_create(
        "req".into(),
        WorkspaceCreateParams {
            source_workspace_id: None,
            cwd: Some(std::env::temp_dir().display().to_string()),
            focus: true,
            label: None,
            env: Default::default(),
            second_column: true,
        },
    );
    let ids = app.state.workspaces[0].tabs[0].layout.pane_ids();
    (app, ids[0], ids[1])
}

fn close_by_api(app: &mut App, pane: crate::layout::PaneId) {
    let pane_id = app.pane_info(0, pane).unwrap().pane_id;
    app.handle_pane_close("close".into(), crate::api::schema::PaneTarget { pane_id });
}

fn close_by_exit(app: &mut App, pane: crate::layout::PaneId) {
    app.handle_internal_event(crate::events::AppEvent::PaneDied {
        pane_id: pane,
        exit_reason: crate::platform::ChildExitReason::Exited,
    });
}

#[tokio::test]
async fn closing_one_of_two_columns_leaves_a_placeholder_beside_the_other() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let closes: [fn(&mut App, crate::layout::PaneId); 2] = [close_by_api, close_by_exit];
    for close in closes {
        let (mut app, left, right) = two_column_space(26);

        close(&mut app, right);

        let layout = &app.state.workspaces[0].tabs[0].layout;
        let ids = layout.pane_ids();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], left);
        assert_eq!(layout.focused(), left);
        assert_eq!(layout.placeholder(), Some(ids[1]));
        shutdown_test_runtimes(&mut app);
    }
}

#[tokio::test]
async fn an_edge_sidebar_lets_one_column_stand_alone() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let (mut app, _, right) = two_column_space(0);

    close_by_api(&mut app, right);

    let layout = &app.state.workspaces[0].tabs[0].layout;
    assert_eq!(layout.pane_count(), 1);
    assert_eq!(layout.placeholder(), None);
    shutdown_test_runtimes(&mut app);
}

#[tokio::test]
async fn workspace_create_stays_at_one_pane_by_default() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let mut app = app_for_create_tests();

    app.handle_workspace_create(
        "req".into(),
        WorkspaceCreateParams {
            source_workspace_id: None,
            cwd: Some(std::env::temp_dir().display().to_string()),
            focus: true,
            label: None,
            env: Default::default(),
            second_column: false,
        },
    );

    assert_eq!(created_pane_rects(&app).len(), 1);
    shutdown_test_runtimes(&mut app);
}

#[tokio::test]
async fn api_workspace_hide_then_unhide_brings_the_space_back() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let mut app = app_for_create_tests();
    app.state.workspaces = vec![Workspace::test_new("away")];
    app.state.workspaces[0].identity_cwd = std::env::temp_dir();
    app.state.active = Some(0);
    app.state.selected = 0;
    app.state.ensure_test_terminals();
    let workspace_id = app.state.workspaces[0].id.clone();

    let response = app.handle_workspace_hide(
        "hide".into(),
        WorkspaceTarget {
            workspace_id: workspace_id.clone(),
        },
    );
    let _: SuccessResponse = serde_json::from_str(&response).unwrap();
    assert!(app.state.workspaces.is_empty());
    assert_eq!(app.state.hidden_spaces.len(), 1);
    assert_eq!(app.state.hidden_spaces[0].display_label(), "away");

    let response = app.handle_workspace_unhide(
        "unhide".into(),
        crate::api::schema::WorkspaceUnhideParams {
            workspace_id,
            focus: true,
        },
    );
    let success: SuccessResponse = serde_json::from_str(&response).unwrap();
    assert!(matches!(
        success.result,
        ResponseResult::WorkspaceCreated { .. }
    ));
    assert_eq!(app.state.workspaces.len(), 1);
    assert_eq!(
        app.state.workspaces[0].custom_name.as_deref(),
        Some("away"),
        "it comes back under the name it had"
    );
    assert_eq!(
        app.state.workspaces[0].tabs[0].layout.pane_ids().len(),
        2,
        "it comes back as a pair, like any new space"
    );
    assert!(app.state.hidden_spaces.is_empty());
    shutdown_test_runtimes(&mut app);
}

// the conversation is what was put away with the space, so hiding keeps what resumes it
#[tokio::test]
async fn api_workspace_hide_remembers_how_to_resume_its_agents() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let mut app = app_for_create_tests();
    app.state.workspaces = vec![Workspace::test_new("away")];
    app.state.workspaces[0].identity_cwd = std::env::temp_dir();
    app.state.active = Some(0);
    app.state.selected = 0;
    app.state.ensure_test_terminals();
    let workspace_id = app.state.workspaces[0].id.clone();
    let root = app.state.workspaces[0].tabs[0].root_pane;
    let terminal_id = app.state.workspaces[0].tabs[0].panes[&root]
        .attached_terminal_id
        .clone();
    let terminal = app.state.terminals.get_mut(&terminal_id).unwrap();
    terminal.cwd = std::env::temp_dir();
    terminal.set_detected_state(
        Some(crate::detect::Agent::Claude),
        crate::detect::AgentState::Idle,
    );
    let session = crate::agent_resume::AgentSessionRef::id("c0ffee");
    terminal.set_hook_authority_with_session_ref(
        "herdr:claude".into(),
        "claude".into(),
        crate::detect::AgentState::Idle,
        None,
        session.clone(),
        Some(1),
    );

    app.handle_workspace_hide(
        "hide".into(),
        WorkspaceTarget {
            workspace_id: workspace_id.clone(),
        },
    );

    assert_eq!(
        app.state.hidden_spaces[0].agents,
        vec![crate::app::state::HiddenAgent {
            agent: "claude".into(),
            cwd: std::env::temp_dir(),
            argv: vec!["claude".into(), "--resume".into(), "c0ffee".into()],
            session: session.clone(),
        }]
    );
    let response = app.handle_workspace_hidden_list("list".into());
    let success: SuccessResponse = serde_json::from_str(&response).unwrap();
    let ResponseResult::HiddenWorkspaceList { workspaces } = success.result else {
        panic!("expected the hidden list, got {response}");
    };
    assert_eq!(
        workspaces,
        vec![crate::api::schema::HiddenWorkspaceInfo {
            workspace_id,
            label: "away".into(),
            cwd: std::env::temp_dir().display().to_string(),
            agents: vec![crate::api::schema::HiddenAgentInfo {
                agent: "claude".into(),
                cwd: std::env::temp_dir().display().to_string(),
                session: Some(crate::api::schema::HiddenAgentSessionInfo {
                    kind: crate::agent_resume::AgentSessionRefKind::Id,
                    value: "c0ffee".into(),
                }),
            }],
        }]
    );
    shutdown_test_runtimes(&mut app);
}

// each agent gets back a pane in the directory it ran in, and no spare shell beside the first
#[tokio::test]
async fn api_workspace_unhide_opens_a_pane_for_each_agent_where_it_ran() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let home = std::env::temp_dir();
    let elsewhere = home.join(format!("herdr-unhide-{}", std::process::id()));
    std::fs::create_dir_all(&elsewhere).unwrap();
    let agent = |cwd: &std::path::Path, id: &str| crate::app::state::HiddenAgent {
        agent: "claude".into(),
        cwd: cwd.to_path_buf(),
        argv: vec!["claude".into(), "--resume".into(), id.into()],
        session: crate::agent_resume::AgentSessionRef::id(id),
    };
    let mut app = app_for_create_tests();
    app.state.remember_hidden_space(
        crate::app::state::HiddenSpace::new("w9".into(), Some("away".into()), home.clone())
            .with_agents(vec![agent(&home, "a"), agent(&elsewhere, "b")]),
    );

    app.handle_workspace_unhide(
        "unhide".into(),
        crate::api::schema::WorkspaceUnhideParams {
            workspace_id: "w9".into(),
            focus: false,
        },
    );

    let tab = &app.state.workspaces[0].tabs[0];
    let cwds: Vec<_> = tab
        .layout
        .pane_ids()
        .into_iter()
        .map(|pane| {
            app.state.terminals[&tab.panes[&pane].attached_terminal_id]
                .cwd
                .clone()
        })
        .collect();
    assert_eq!(cwds, vec![home, elsewhere.clone()]);
    assert!(app.state.hidden_spaces.is_empty());
    shutdown_test_runtimes(&mut app);
    let _ = std::fs::remove_dir(&elsewhere);
}

// a lone column leaves a centred sidebar no seam, so it falls back to the edge
#[tokio::test]
async fn api_workspace_unhide_keeps_a_shell_beside_a_lone_agent() {
    use super::super::super::test_support::shutdown_test_runtimes;

    let home = std::env::temp_dir();
    let mut app = app_for_create_tests();
    app.state.remember_hidden_space(
        crate::app::state::HiddenSpace::new("w9".into(), Some("away".into()), home.clone())
            .with_agents(vec![crate::app::state::HiddenAgent {
                agent: "claude".into(),
                cwd: home.clone(),
                argv: vec!["claude".into(), "--resume".into(), "a".into()],
                session: crate::agent_resume::AgentSessionRef::id("a"),
            }]),
    );

    app.handle_workspace_unhide(
        "unhide".into(),
        crate::api::schema::WorkspaceUnhideParams {
            workspace_id: "w9".into(),
            focus: false,
        },
    );

    let tab = &app.state.workspaces[0].tabs[0];
    assert_eq!(tab.layout.pane_ids().len(), 2);
    shutdown_test_runtimes(&mut app);
}

#[test]
fn api_workspace_unhide_rejects_an_unknown_id() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = App::new(
        &Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );

    let response = app.handle_workspace_unhide(
        "req".into(),
        crate::api::schema::WorkspaceUnhideParams {
            workspace_id: "ws_missing".into(),
            focus: false,
        },
    );

    let error: crate::api::schema::ErrorResponse = serde_json::from_str(&response).unwrap();
    assert_eq!(error.error.code, "hidden_workspace_not_found");
}

#[test]
fn api_workspace_remove_hidden_drops_only_that_entry() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = App::new(
        &Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );
    for id in ["w1", "w2"] {
        app.state
            .remember_hidden_space(crate::app::state::HiddenSpace::new(
                id.into(),
                None,
                std::env::temp_dir().join(id),
            ));
    }
    let remove = |app: &mut App| {
        app.handle_workspace_remove_hidden(
            "req".into(),
            WorkspaceTarget {
                workspace_id: "w1".into(),
            },
        )
    };

    let success: SuccessResponse = serde_json::from_str(&remove(&mut app)).unwrap();
    assert_eq!(success.result, ResponseResult::Ok {});
    assert_eq!(
        app.state
            .hidden_spaces
            .iter()
            .map(|hidden| hidden.id.as_str())
            .collect::<Vec<_>>(),
        ["w2"]
    );

    let error: crate::api::schema::ErrorResponse = serde_json::from_str(&remove(&mut app)).unwrap();
    assert_eq!(error.error.code, "hidden_workspace_not_found");
}

// hiding needs no explicit group intent: the parent takes its group, as close with intent would
#[test]
fn api_workspace_hide_noncontiguous_group_preserves_adversarial_identity_state() {
    let mut app = app_with_worktree_group();
    let parent = app.state.workspaces.remove(0);
    let linked = app.state.workspaces.remove(0);
    app.state = crate::app::state::AppState::test_with_adversarial_identity_state();
    let survivor_id = app.state.workspaces[0].id.clone();
    app.state.workspaces.insert(0, parent);
    app.state.workspaces.push(linked);
    app.state.active = Some(1);
    app.state.selected = 1;
    app.state.mode = crate::app::Mode::Terminal;
    app.state.ensure_test_terminals();
    app.state.assert_invariants_for_test();
    let parent_id = app.public_workspace_id(0);
    let linked_id = app.public_workspace_id(2);

    let request = serde_json::from_value(serde_json::json!({
        "id": "req",
        "method": "workspace.hide",
        "params": { "workspace_id": parent_id }
    }))
    .unwrap();
    let response = app.handle_api_request(request);
    let _: SuccessResponse = serde_json::from_str(&response).unwrap();

    app.state.assert_invariants_for_test();
    assert_eq!(
        app.state
            .workspaces
            .iter()
            .map(|workspace| workspace.id.clone())
            .collect::<Vec<_>>(),
        [survivor_id]
    );
    assert_eq!(
        app.state
            .hidden_spaces
            .iter()
            .map(|hidden| hidden.id.clone())
            .collect::<Vec<_>>(),
        [linked_id.clone(), parent_id.clone()]
    );
    let closed_events = app
        .event_hub
        .events_after(0)
        .into_iter()
        .filter_map(|(_, event)| match event.data {
            EventData::WorkspaceClosed { workspace_id, .. } => Some(workspace_id),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(closed_events, [parent_id, linked_id]);
}

#[test]
fn api_workspace_hide_of_a_duplicate_repo_parent_hides_only_that_space() {
    let mut app = app_with_worktree_group();
    let mut duplicate = Workspace::test_new("duplicate");
    duplicate.worktree_space = app.state.workspaces[0].worktree_space.clone();
    app.state.workspaces.push(duplicate);
    app.state.ensure_test_terminals();
    let duplicate_id = app.public_workspace_id(2);

    let response = app.handle_workspace_hide(
        "req".into(),
        WorkspaceTarget {
            workspace_id: duplicate_id.clone(),
        },
    );

    let _: SuccessResponse = serde_json::from_str(&response).unwrap();
    assert_eq!(app.state.workspaces.len(), 2);
    assert_eq!(
        app.state
            .hidden_spaces
            .iter()
            .map(|hidden| hidden.id.clone())
            .collect::<Vec<_>>(),
        [duplicate_id]
    );
    app.state.assert_invariants_for_test();
}
