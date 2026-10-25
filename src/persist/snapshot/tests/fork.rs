use super::*;

// a hidden space is only worth hiding if it survives a restart
#[test]
fn a_cold_load_brings_hidden_spaces_back_hidden() {
    let mut state = state_with_workspaces(&["one"]);
    state.hidden_spaces = vec![
        crate::app::state::HiddenSpace::new("w7".into(), None, PathBuf::from("/repo/auto")),
        crate::app::state::HiddenSpace::new(
            "w3".into(),
            Some("away".into()),
            PathBuf::from("/repo/away"),
        ),
    ];

    let json = serde_json::to_string(&capture_from_state(&state)).unwrap();
    let loaded = parse_snapshot(&json).unwrap();

    assert_eq!(loaded.workspaces.len(), 1);
    assert_eq!(
        crate::app::state::AppState::hidden_spaces_from_snapshot(&loaded.hidden_spaces),
        state.hidden_spaces
    );
}

// the agents are the point of taking a space back, so they come back with it; a command no resume would type does not
#[test]
fn a_hidden_spaces_agents_survive_a_restart_and_a_bad_command_does_not() {
    let mut state = state_with_workspaces(&["one"]);
    let agent = |argv: &[&str]| crate::app::state::HiddenAgent {
        agent: "claude".into(),
        cwd: PathBuf::from("/repo/away/app"),
        argv: argv.iter().map(|word| word.to_string()).collect(),
        session: Some(crate::agent_resume::AgentSessionRef::id("c0ffee").unwrap()),
    };
    let resumed = agent(&["claude", "--resume", "c0ffee"]);
    state.hidden_spaces = vec![crate::app::state::HiddenSpace::new(
        "w3".into(),
        Some("away".into()),
        PathBuf::from("/repo/away"),
    )
    .with_agents(vec![resumed.clone(), agent(&["/bin/rm", "-rf", "/"])])];

    let json = serde_json::to_string(&capture_from_state(&state)).unwrap();
    let loaded = crate::app::state::AppState::hidden_spaces_from_snapshot(
        &parse_snapshot(&json).unwrap().hidden_spaces,
    );

    assert_eq!(loaded[0].agents, vec![resumed]);
}

#[test]
fn a_session_saved_before_hiding_existed_loads_with_nothing_hidden() {
    let snapshot = parse_snapshot(include_str!(
        "../../../../tests/fixtures/session/current-herdr-session.json"
    ))
    .unwrap();

    assert!(snapshot.hidden_spaces.is_empty());
    let json = serde_json::to_string(&snapshot).unwrap();
    assert!(
        !json.contains("hidden_spaces"),
        "an empty list stays out of the file"
    );
}

#[test]
fn capture_keeps_the_terminal_title_and_survives_a_json_roundtrip() {
    let mut state = state_with_workspaces(&["one"]);
    let root = state.workspaces[0].tabs[0].root_pane;
    state.ensure_test_terminals();
    let terminal_id = state.workspaces[0].tabs[0].panes[&root]
        .attached_terminal_id
        .clone();
    let terminal = state.terminals.get_mut(&terminal_id).unwrap();
    terminal.set_terminal_title(Some("✳ 审视单选题翻译质量".into()));

    let snapshot = capture_from_state(&state);
    let json = serde_json::to_string(&snapshot).expect("serialize");
    let reloaded: SessionSnapshot = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(
        reloaded.workspaces[0].tabs[0].panes[&root.raw()]
            .terminal_title
            .as_deref(),
        Some("✳ 审视单选题翻译质量")
    );
}
