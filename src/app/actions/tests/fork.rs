use super::*;

#[test]
fn a_watched_completion_still_holds_its_colour() {
    let mut state = app_with_workspaces(&["active", "background"]);
    state.active = Some(0);
    state.outer_terminal_focus = Some(true);
    let terminal_id_of = |state: &AppState, ws_idx: usize| {
        let pane_id = *state.workspaces[ws_idx].panes.keys().next().unwrap();
        let terminal_id = state.workspaces[ws_idx].panes[&pane_id]
            .attached_terminal_id
            .clone();
        (pane_id, terminal_id)
    };
    for ws_idx in [0, 1] {
        let (pane_id, terminal_id) = terminal_id_of(&state, ws_idx);
        state.terminals.get_mut(&terminal_id).unwrap().state = AgentState::Working;
        state.handle_app_event(AppEvent::StateChanged {
            pane_id,
            agent: Some(Agent::Pi),
            state: AgentState::Idle,
            visible_blocker: false,
            visible_working: false,
            process_exited: false,
            observed_at: std::time::Instant::now(),
        });
    }

    let (watched_pane, watched) = terminal_id_of(&state, 0);
    assert!(state.workspaces[0].panes[&watched_pane].seen);
    assert!(state.acknowledged_at.contains_key(&watched));
    // one finished out of sight is still unseen, so nothing has been reached yet
    let (_, unwatched) = terminal_id_of(&state, 1);
    assert!(!state.acknowledged_at.contains_key(&unwatched));
}
