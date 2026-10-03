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
