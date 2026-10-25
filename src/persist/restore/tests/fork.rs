use super::*;

// a new space must not take the id a hidden one will be looked up by
#[test]
fn restore_reserves_the_ids_of_hidden_spaces() {
    let snapshot = SessionSnapshot {
        version: super::super::super::snapshot::SNAPSHOT_VERSION,
        workspaces: Vec::new(),
        active: None,
        selected: 0,
        sidebar_width: None,
        sidebar_section_split: None,
        collapsed_space_keys: Default::default(),
        hidden_spaces: vec![super::super::super::snapshot::HiddenSpaceSnapshot {
            id: "wZ".into(),
            label: Some("away".into()),
            cwd: "/repo/away".into(),
            agents: Vec::new(),
        }],
    };
    let (events, _event_rx) = mpsc::channel(4);

    let (workspaces, _terminals, _runtimes) = restore(
        &snapshot,
        None,
        24,
        80,
        0,
        test_restore_shell(),
        crate::config::ShellModeConfig::NonLogin,
        false,
        events,
        Arc::new(Notify::new()),
        Arc::new(RenderSignal::new()),
    );

    assert!(workspaces.is_empty());
    let generated = crate::workspace::generate_workspace_id();
    assert!(
        crate::workspace::public_workspace_number(&generated)
            > crate::workspace::public_workspace_number("wZ"),
        "{generated} must come after the hidden wZ"
    );
}
