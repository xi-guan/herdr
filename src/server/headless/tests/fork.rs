use super::*;

// the client places its sidebar from the snapshot paired with the very surface it sits in
#[tokio::test]
async fn a_reserving_shell_is_told_where_its_columns_were_left() {
    let mut server = test_headless_server();
    let mut workspace = crate::workspace::Workspace::test_new("centered");
    let left = workspace.tabs[0].root_pane;
    let right = workspace.test_split(ratatui::layout::Direction::Horizontal);
    let single_tab = workspace.test_add_tab(Some("single"));
    let single = workspace.tabs[single_tab].root_pane;
    for (pane, text) in [
        (left, &b"LEFT"[..]),
        (right, &b"RIGHT"[..]),
        (single, &b"SINGLE"[..]),
    ] {
        workspace.insert_test_runtime(
            pane,
            crate::terminal::TerminalRuntime::test_with_screen_bytes(10, 5, text),
        );
    }
    server.app.state.workspaces = vec![workspace];
    server.app.state.active = Some(0);
    server.app.state.selected = 0;
    server.app.state.mode = crate::app::Mode::Terminal;
    let (writer, control, render) = test_client_writer();
    assert!(
        server.handle_server_event(ServerEvent::ClientShellConnected {
            surface_reuse: false,
            surface_delta: false,
            surface_scroll: false,
            surface_reserved_columns: 26,
            client_id: 31,
            surface_cols: 106,
            surface_rows: 19,
            cell_width_px: 0,
            cell_height_px: 0,
            pixel_mouse: false,
            direct_graphics: false,
            endpoint_keybindings: false,
            mouse_capture: false,
            surface_active: true,
            writer,
        })
    );
    let seed = client_shell_snapshot(&control);
    assert_eq!(seed.surface_reservation, None);
    // the hidden single-pane tab keeps the reservation at its edge, not on a seam it lacks
    let single_size = server.app.state.workspaces[0].test_runtimes[&single].current_size();
    assert_eq!(single_size.1, 106 - 26 - 1);

    server.render_and_stream();
    let snapshot = client_shell_snapshot(&control);
    let surface = recv_pane_surface(&render, "centered surface");
    assert_eq!(surface.projection_revision, snapshot.revision);
    assert_eq!(
        snapshot.surface_reservation,
        Some(protocol::SurfaceRect {
            x: 40,
            y: 0,
            width: 26,
            height: 19,
        })
    );
    assert_eq!((surface.frame.width, surface.frame.height), (106, 19));
    let mut rects: Vec<_> = surface.panes.iter().map(|pane| pane.rect).collect();
    rects.sort_by_key(|rect| rect.x);
    assert_eq!(rects[0].x + rects[0].width, 40);
    assert_eq!(rects[1].x, 66);
    assert!(surface.splits.is_empty());
    shutdown_test_runtimes(&mut server);
}

#[tokio::test]
async fn typing_into_a_pane_lets_go_of_its_held_border_colour() {
    let mut server = test_headless_server();
    let mut input_rx = install_focused_test_runtime(&mut server, b"\x1b[?1003h\x1b[?1006h");
    let pane_id = server.app.session_snapshot().focused_pane_id.unwrap();
    let root_pane = server.app.state.workspaces[0].tabs[0].root_pane;
    let terminal_id = server.app.state.workspaces[0]
        .terminal_id(root_pane)
        .unwrap()
        .clone();
    server.clients.insert(
        11,
        ClientConnection::new_with_mode(
            ClientConnectionMode::ClientShell,
            (80, 24),
            crate::kitty_graphics::HostCellSize::default(),
            1,
            RenderEncoding::SemanticFrame,
            None,
        ),
    );
    server.foreground_client_id = Some(11);
    assert!(server.claim_unowned_shell_tab_geometry(11, false));
    assert!(server
        .app
        .state
        .hold_acknowledged(vec![terminal_id.clone()]));
    let input = |events| ServerEvent::ClientShellPaneInput {
        client_id: 11,
        pane_id: pane_id.clone(),
        events,
    };

    // pointing at the pane is not an answer to it
    let render_impact = server.handle_server_event_with_render_impact(input(vec![
        crate::protocol::ClientPaneInputEvent::Mouse {
            kind: crate::protocol::ClientMouseKind::Moved,
            position: crate::protocol::ClientMousePosition::Cell { column: 2, row: 1 },
            geometry: None,
            modifiers: 0,
            lines: 0,
        },
    ]));
    assert_eq!(render_impact, RenderImpact::None);
    assert!(input_rx.try_recv().is_ok(), "motion must reach the PTY");
    assert!(server.app.state.acknowledged_at.contains_key(&terminal_id));

    let render_impact = server.handle_server_event_with_render_impact(input(vec![
        crate::protocol::ClientPaneInputEvent::TextCommit("x".to_owned()),
    ]));
    assert_eq!(
        render_impact,
        RenderImpact::Full,
        "the border has to be repainted without its held colour"
    );
    assert_eq!(
        input_rx.try_recv().expect("text must reach the PTY"),
        Bytes::from_static(b"x")
    );
    assert!(server.app.state.next_acknowledged_hold_expiry().is_none());
    shutdown_test_runtimes(&mut server);
}

#[tokio::test]
async fn a_held_border_colour_runs_out_on_the_scheduled_pass() {
    let mut server = test_headless_server();
    let held_at = std::time::Instant::now();
    let terminal_id = crate::terminal::TerminalId::alloc();
    server
        .app
        .state
        .acknowledged_at
        .insert(terminal_id.clone(), held_at);

    server.handle_scheduled_tasks_headless(held_at, false);
    assert!(server.app.state.acknowledged_at.contains_key(&terminal_id));

    assert!(
        server.handle_scheduled_tasks_headless(
            held_at + crate::app::AppState::ACKNOWLEDGED_HOLD,
            false
        ),
        "the expiry has to request the repaint that drops the colour"
    );
    assert!(server.app.state.acknowledged_at.is_empty());
}
