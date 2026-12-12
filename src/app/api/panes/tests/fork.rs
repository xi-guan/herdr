use super::*;

#[tokio::test]
async fn api_pane_content_revisions_report_each_panes_settled_revision() {
    let (mut app, public_pane_id, pane_id) = app_with_scrollback_runtime();
    let runtime = app
        .state
        .runtime_for_pane_in_workspace(&app.terminal_runtimes, 0, pane_id)
        .expect("runtime");
    runtime.test_process_pty_bytes(b"more output\n");
    let settled = runtime.settled_content_revision();
    app.state.workspaces[0].test_split(ratatui::layout::Direction::Horizontal);
    app.state.ensure_test_terminals();
    let revisions = |app: &App, pane_id: Option<&str>| -> serde_json::Value {
        let response = app.handle_pane_content_revisions(
            "req".into(),
            PaneContentRevisionsParams {
                pane_id: pane_id.map(str::to_string),
            },
        );
        serde_json::from_str(&response).unwrap()
    };

    assert_eq!(
        revisions(&app, None)["result"]["panes"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(settled > 0 && settled.is_multiple_of(2));
    assert_eq!(
        revisions(&app, Some(&public_pane_id))["result"]["panes"],
        serde_json::json!([{
            "pane_id": public_pane_id,
            "workspace_id": app.public_workspace_id(0),
            "revision": settled,
        }])
    );
    assert_eq!(
        revisions(&app, Some("w9:p9"))["error"]["code"],
        "pane_not_found"
    );
}

#[test]
fn api_pane_seen_settles_a_done_pane_without_moving_focus() {
    let mut app = app_with_linked_worktree();
    app.state.workspaces.push(Workspace::test_new("other"));
    let target_pane = app.state.workspaces[1].tabs[0].root_pane;
    app.state.ensure_test_terminals();
    let terminal_id = app.state.workspaces[1].tabs[0].panes[&target_pane]
        .attached_terminal_id
        .clone();
    app.state.terminals.get_mut(&terminal_id).unwrap().state = crate::detect::AgentState::Idle;
    app.state.workspaces[1].tabs[0]
        .panes
        .get_mut(&target_pane)
        .unwrap()
        .seen = false;
    app.state.switch_workspace(0);
    let focused_before = app.state.workspaces[0].focused_pane_id();
    let target_public = app.public_pane_id(1, target_pane).unwrap();
    assert_eq!(
        app.pane_info(1, target_pane).unwrap().agent_status,
        crate::api::schema::AgentStatus::Done
    );

    let response = app.handle_pane_seen(
        "req".into(),
        PaneTarget {
            pane_id: target_public,
        },
    );

    let success: SuccessResponse = serde_json::from_str(&response).unwrap();
    let ResponseResult::PaneInfo { pane } = success.result else {
        panic!("expected pane info response");
    };
    assert_eq!(pane.agent_status, crate::api::schema::AgentStatus::Idle);
    assert_eq!(app.state.active, Some(0));
    assert_eq!(app.state.workspaces[0].focused_pane_id(), focused_before);
}

#[test]
fn api_pane_seen_rejects_invalid_pane_id() {
    let mut app = app_with_linked_worktree();

    let response = app.handle_pane_seen(
        "req".into(),
        PaneTarget {
            pane_id: "pane_missing".into(),
        },
    );

    assert!(response.contains("pane_not_found"), "{response}");
}
