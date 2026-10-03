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
