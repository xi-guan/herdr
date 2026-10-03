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
