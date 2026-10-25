use super::*;

#[test]
fn agent_rows_show_a_reported_title_in_place_of_the_terminal_title() {
    let mut projected = snapshot();
    projected.agents = vec![ClientShellAgent {
        pane_id: "pane_1".into(),
        workspace_id: "ws_1".into(),
        tab_id: "tab_1".into(),
        name: None,
        display_agent: None,
        agent: Some("pi".into()),
        title: Some("fix pi".into()),
        terminal_title: Some("π - herdr".into()),
        terminal_title_stripped: Some("π - herdr".into()),
        agent_status: AgentStatus::Idle,
        state_change_seq: 1,
        state_labels: Vec::new(),
        tokens: Vec::new(),
        focused: true,
    }];
    let mut config = Config::default();
    config.ui.sidebar.agents.rows = vec![vec![
        crate::config::AgentSidebarToken::Agent,
        crate::config::AgentSidebarToken::TerminalTitleStripped,
    ]];
    for view in [
        preferences::SidebarView::Agents,
        preferences::SidebarView::Spaces,
    ] {
        let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
        state.sidebar_view = view;
        state.set_snapshot(Box::new(projected.clone()));
        state.set_pane_surface(surface());

        let frame = state.compose(106, 30).expect("agent sidebar frame");
        let text = frame
            .cells
            .chunks(frame.width as usize)
            .map(|row| {
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        // a title joins the agent with a space, where a pane name would take a dot
        assert!(text.contains("π fix pi"), "{view:?} frame: {text}");
        assert!(!text.contains("π - herdr"), "{view:?} frame: {text}");
    }
}
