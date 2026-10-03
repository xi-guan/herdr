use super::*;

#[test]
fn hiding_the_same_space_twice_leaves_one_row() {
    let mut state = app_with_workspaces(&["a"]);
    let hidden = HiddenSpace::new(
        state.workspaces[0].id.clone(),
        Some("a".into()),
        "/repo/a".into(),
    );
    state.remember_hidden_space(hidden.clone());
    state.remember_hidden_space(hidden.clone());

    assert_eq!(state.hidden_spaces.len(), 1);
    assert_eq!(state.forget_hidden_space(&hidden.id), Some(hidden));
    assert!(state.hidden_spaces.is_empty());
}

#[test]
fn hiding_a_reopened_space_replaces_its_older_row() {
    let mut state = app_with_workspaces(&["a"]);
    let older = HiddenSpace::new("w1".into(), None, "/repo/rtk".into());
    let renamed = HiddenSpace::new("w2".into(), Some("sandbox".into()), "/repo/rtk".into());
    let newer = HiddenSpace::new("w3".into(), None, "/repo/rtk".into());
    state.remember_hidden_space(older);
    state.remember_hidden_space(renamed.clone());
    state.remember_hidden_space(newer.clone());

    assert_eq!(state.hidden_spaces, vec![newer, renamed]);
}

#[test]
fn loading_keeps_only_the_newest_row_of_a_space() {
    let row = |id: &str, cwd: &str| crate::persist::HiddenSpaceSnapshot {
        id: id.into(),
        label: None,
        cwd: cwd.into(),
        agents: Vec::new(),
    };
    let loaded = AppState::hidden_spaces_from_snapshot(&[
        row("w3", "/repo/rtk"),
        row("w2", "/repo/radar"),
        row("w1", "/repo/rtk"),
    ]);

    let ids: Vec<_> = loaded.iter().map(|hidden| hidden.id.as_str()).collect();
    assert_eq!(ids, ["w3", "w2"]);
}

// an auto-named space comes back under the same name, because the name was always the directory
#[test]
fn a_hidden_space_without_a_custom_name_reads_as_its_directory() {
    let hidden = HiddenSpace::new("ws_1".into(), None, "/repo/herdr".into());

    assert_eq!(hidden.display_label(), "herdr");
}

#[test]
#[should_panic(expected = "shares its id with an open workspace")]
fn invariants_reject_a_hidden_space_that_is_still_open() {
    let mut state = AppState::test_with_adversarial_identity_state();
    let open_id = state.workspaces[0].id.clone();
    state.hidden_spaces = vec![HiddenSpace::new(open_id, None, "/repo/open".into())];

    state.assert_invariants_for_test();
}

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
