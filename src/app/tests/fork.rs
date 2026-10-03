use super::*;

#[test]
fn headless_next_loop_deadline_wakes_when_a_held_border_colour_runs_out() {
    let mut app = test_app();
    let now = Instant::now();
    app.config_diagnostic_deadline = None;
    app.toast_deadline = None;
    app.next_auto_update_check = None;
    app.session_save_deadline = None;
    app.state.workspaces.clear();
    app.state
        .acknowledged_at
        .insert(crate::terminal::TerminalId::alloc(), now);

    assert_eq!(
        app.next_headless_loop_deadline_with_git_refresh(now, false, true),
        Some(now + AppState::ACKNOWLEDGED_HOLD)
    );
}
