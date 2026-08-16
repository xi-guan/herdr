use super::*;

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
