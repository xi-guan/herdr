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

#[test]
fn client_shell_focus_takes_attached_pane_on_its_tab() {
    with_client_shell_and_attached_pane(|server, terminal_id, _second_tab_id, shell_size| {
        assert!(send_focus(server, 1, true));

        assert!(!attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), shell_size);
    });
}

#[test]
fn client_shell_focus_on_another_tab_keeps_attached_pane() {
    with_client_shell_and_attached_pane(|server, terminal_id, second_tab_id, _shell_size| {
        server.clients.insert(
            3,
            ClientConnection::new(
                (90, 30),
                crate::kitty_graphics::HostCellSize::default(),
                3,
                RenderEncoding::SemanticFrame,
                None,
            ),
        );
        server.reconcile_client_shell_locations();
        assert!(server.focus_shell_client_on_tab(3, &second_tab_id));
        assert!(send_focus(server, 3, true));
        assert!(attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), (30, 100));

        // still the pane tab's geometry controller, but no longer viewing it
        assert!(server.focus_shell_client_on_tab(1, &second_tab_id));
        assert!(send_focus(server, 1, true));
        assert!(attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), (30, 100));
    });
}

#[test]
fn terminal_attach_focus_relocks_at_last_resize() {
    with_client_shell_and_attached_pane(|server, terminal_id, _second_tab_id, shell_size| {
        assert!(send_focus(server, 1, true));
        resize_attach_client(server, 2, 90, 20);
        assert_eq!(attached_pane_size(server, &terminal_id), shell_size);

        assert!(send_focus(server, 2, true));
        assert!(attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), (20, 90));

        assert!(!send_focus(server, 2, false));
        assert!(attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), (20, 90));
    });
}

#[test]
fn terminal_attach_resize_waits_while_client_shell_holds_pane() {
    with_client_shell_and_attached_pane(|server, terminal_id, _second_tab_id, shell_size| {
        assert!(send_focus(server, 1, true));
        resize_attach_client(server, 2, 90, 20);

        assert!(!attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), shell_size);
        assert_eq!(server.clients[&2].terminal_size, (90, 20));
    });
}

#[test]
fn client_shell_disconnect_relocks_attached_pane() {
    with_client_shell_and_attached_pane(|server, terminal_id, _second_tab_id, _shell_size| {
        assert!(send_focus(server, 1, true));
        resize_attach_client(server, 2, 90, 20);

        assert!(server.handle_server_event(ServerEvent::ClientDisconnected { client_id: 1 }));
        assert!(attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), (20, 90));
    });
}

#[test]
fn terminal_observe_focus_leaves_attached_pane_alone() {
    with_client_shell_and_attached_pane(|server, terminal_id, _second_tab_id, shell_size| {
        connect_pending_terminal_client(server, 3);
        assert!(
            server.handle_server_event(ServerEvent::ClientObserveTerminal {
                client_id: 3,
                target: terminal_id.to_string(),
            })
        );
        assert!(send_focus(server, 1, true));

        assert!(!send_focus(server, 3, true));
        assert!(!attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), shell_size);
    });
}

#[test]
fn focused_client_shell_switching_to_attached_tab_takes_pane() {
    with_client_shell_and_attached_pane(|server, terminal_id, second_tab_id, shell_size| {
        let first_tab_id = server.shell_tab_id_for_client(1).expect("first tab id");
        assert!(server.focus_shell_client_on_tab(1, &second_tab_id));
        assert!(send_focus(server, 1, true));
        assert!(attached_pane_locked(server, &terminal_id));

        assert!(server.focus_shell_client_on_tab(1, &first_tab_id));
        assert!(server.claim_shell_tab_geometry(1, false));
        assert!(!attached_pane_locked(server, &terminal_id));
        assert_eq!(attached_pane_size(server, &terminal_id), shell_size);
    });
}

#[test]
fn focused_terminal_attach_reaches_its_finished_pane() {
    with_terminal_attach_on_background_tab(|server, pane_id, terminal_id| {
        server.app.state.toast_config.delay_seconds = 5;
        finish_agent(server, pane_id, &terminal_id);
        assert!(!pane_seen(server, pane_id));
        assert!(server
            .app
            .state
            .pending_agent_notifications
            .contains_key(&pane_id));
        let before = agent_status_events(server).len();

        assert!(send_focus(server, 2, true));
        assert!(pane_seen(server, pane_id));
        assert!(server.app.state.acknowledged_at.contains_key(&terminal_id));
        assert!(server.app.state.pending_agent_notifications.is_empty());
        let public_pane_id = server
            .app
            .public_pane_id(0, pane_id)
            .expect("public pane id");
        assert_eq!(
            agent_status_events(server)[before..],
            [(public_pane_id, api::schema::AgentStatus::Idle)]
        );

        // coming back to a pane already reached has nothing new to announce
        assert!(!send_focus(server, 2, false));
        assert!(send_focus(server, 2, true));
        assert_eq!(agent_status_events(server).len(), before + 1);
    });
}

#[test]
fn unfocused_terminal_attach_leaves_finished_pane_unseen() {
    with_terminal_attach_on_background_tab(|server, pane_id, terminal_id| {
        server.app.state.toast_config.delay_seconds = 5;
        finish_agent(server, pane_id, &terminal_id);
        assert!(!send_focus(server, 2, false));
        assert!(!pane_seen(server, pane_id));

        // a panel sent to the background stops watching before the agent finishes
        assert!(send_focus(server, 2, true));
        assert!(server.app.state.pending_agent_notifications.is_empty());
        assert!(!send_focus(server, 2, false));
        finish_agent(server, pane_id, &terminal_id);
        assert!(!pane_seen(server, pane_id));
        assert!(server
            .app
            .state
            .pending_agent_notifications
            .contains_key(&pane_id));
    });
}

#[test]
fn completion_watched_through_focused_terminal_attach_stays_seen() {
    with_terminal_attach_on_background_tab(|server, pane_id, terminal_id| {
        server.app.state.toast_config.delay_seconds = 5;
        assert!(send_focus(server, 2, true));
        finish_agent(server, pane_id, &terminal_id);

        assert!(pane_seen(server, pane_id));
        assert!(server.app.state.acknowledged_at.contains_key(&terminal_id));
        assert!(server.app.state.toast.is_none());
        assert!(server.app.state.pending_agent_notifications.is_empty());
    });
}

#[test]
fn completion_after_focused_terminal_attach_disconnects_is_unseen() {
    with_terminal_attach_on_background_tab(|server, pane_id, terminal_id| {
        assert!(send_focus(server, 2, true));
        server.handle_server_event(ServerEvent::ClientDisconnected { client_id: 2 });
        assert!(server.app.state.attach_watched_terminals.is_empty());

        finish_agent(server, pane_id, &terminal_id);
        assert!(!pane_seen(server, pane_id));
    });
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn server_exit_closes_stubborn_panes_together() {
    const PANES: u32 = 8;
    let mut server = test_headless_server();
    let dir = server.client_socket_path.parent().unwrap().to_path_buf();
    let mut ready_files = Vec::new();
    for index in 0..PANES {
        let ready = dir.join(format!("ready-{index}"));
        let runtime = crate::terminal::TerminalRuntime::spawn_argv_command(
            crate::layout::PaneId::from_raw(90_000 + index),
            24,
            80,
            dir.clone(),
            &[
                "/bin/sh".into(),
                "-c".into(),
                "trap '' HUP TERM; : > \"$0\"; exec sleep 30".into(),
                ready.display().to_string(),
            ],
            &Default::default(),
            crate::pane::AgentDetection::Disabled,
            0,
            Default::default(),
            None,
            server.app.event_tx.clone(),
            server.app.render_notify.clone(),
            server.app.render_dirty.clone(),
        )
        .expect("spawn stubborn pane");
        server
            .app
            .terminal_runtimes
            .insert(crate::terminal::TerminalId::alloc(), runtime);
        ready_files.push(ready);
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready_files.iter().all(|path| path.exists()) {
        assert!(Instant::now() < deadline, "panes must ignore HUP and TERM");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let pids: Vec<u32> = server
        .app
        .terminal_runtimes
        .values()
        .filter_map(|runtime| runtime.child_pid())
        .collect();
    assert_eq!(pids.len(), PANES as usize);

    server.initiate_shutdown();
    let started = Instant::now();
    server.run().await.expect("server loop shuts down cleanly");
    drop(server);
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_secs(2),
        "closing {PANES} panes took {elapsed:?}"
    );
    assert!(pids
        .iter()
        .all(|pid| !crate::platform::process_exists(*pid)));
    let _ = fs::remove_dir_all(dir);
}

#[cfg(unix)]
fn server_with_sleeping_agents(count: usize) -> (HeadlessServer, Vec<crate::terminal::TerminalId>) {
    let mut server = test_headless_server();
    server.app.resume_agents_when_viewed = true;
    server.app.state.workspaces = (0..count)
        .map(|index| crate::workspace::Workspace::test_new(&format!("asleep-{index}")))
        .collect();
    server.app.state.active = Some(0);
    server.app.state.mode = crate::app::Mode::Terminal;
    server.app.state.ensure_test_terminals();
    let terminal_ids = server
        .app
        .state
        .workspaces
        .iter()
        .map(|ws| ws.terminal_id(ws.tabs[0].root_pane).unwrap().clone())
        .collect::<Vec<_>>();
    for terminal_id in &terminal_ids {
        let terminal = server.app.state.terminals.get_mut(terminal_id).unwrap();
        let _ = terminal.set_detected_state_with_screen_signals_at(
            Some(crate::detect::Agent::Codex),
            crate::detect::AgentState::Idle,
            false,
            false,
            false,
            false,
            Instant::now(),
        );
        terminal.pending_agent_resume_plan = Some(crate::agent_resume::AgentResumePlan {
            agent: "codex".into(),
            argv: vec!["/bin/sh".into(), "-c".into(), "sleep 5".into()],
            dedupe_key: terminal_id.to_string(),
        });
    }
    (server, terminal_ids)
}

#[cfg(unix)]
fn awake(server: &HeadlessServer, terminal_ids: &[crate::terminal::TerminalId]) -> Vec<bool> {
    terminal_ids
        .iter()
        .map(|id| server.app.terminal_runtimes.get(id).is_some())
        .collect()
}

#[cfg(unix)]
#[tokio::test]
async fn sleeping_agents_wake_in_the_tab_of_every_connected_client() {
    let (mut server, terminal_ids) = server_with_sleeping_agents(3);
    let _first = connect_matching_test_shell(&mut server, 1);
    let _second = connect_matching_test_shell(&mut server, 2);
    for (client_id, ws_idx) in [(1, 1), (2, 2)] {
        let tab_id = server.app.public_tab_id(ws_idx, 0).unwrap();
        assert!(server.focus_shell_client_on_tab(client_id, &tab_id));
    }
    server.app.state.active = Some(1);

    let start = Instant::now();
    for second in 1..5 {
        server.handle_scheduled_tasks_headless(start + Duration::from_secs(second), false);
    }

    assert_eq!(awake(&server, &terminal_ids), [false, true, true]);
    shutdown_test_runtimes(&mut server);
}

#[cfg(unix)]
fn send_to_sleeping_pane(
    server: &mut HeadlessServer,
    method: api::schema::Method,
) -> std::sync::mpsc::Receiver<String> {
    let (respond_to, response_rx) = std::sync::mpsc::channel();
    server.handle_api_request_with_shutdown_check(api::ApiRequestMessage {
        request: api::schema::Request {
            id: "req".into(),
            method,
        },
        respond_to,
        response_write_complete: None,
    });
    response_rx
}

#[cfg(unix)]
#[tokio::test]
async fn a_request_to_a_sleeping_agent_waits_until_it_takes_input() {
    let (mut server, terminal_ids) = server_with_sleeping_agents(2);
    server.render_and_stream();
    let pane_id = server.app.state.workspaces[1].tabs[0].root_pane;
    let target = server.app.public_pane_id(1, pane_id).unwrap();

    let list = send_to_sleeping_pane(
        &mut server,
        api::schema::Method::AgentList(api::schema::EmptyParams::default()),
    );
    assert!(list.try_recv().unwrap().contains(&target));
    assert_eq!(awake(&server, &terminal_ids), [false, false]);

    let text = send_to_sleeping_pane(
        &mut server,
        api::schema::Method::PaneSendText(api::schema::PaneSendTextParams {
            pane_id: target.clone(),
            text: "first".into(),
        }),
    );
    let keys = send_to_sleeping_pane(
        &mut server,
        api::schema::Method::AgentSendKeys(api::schema::AgentSendKeysParams {
            target,
            keys: vec!["enter".into()],
        }),
    );
    assert_eq!(awake(&server, &terminal_ids), [false, true]);

    let (runtime, mut typed) = crate::terminal::TerminalRuntime::test_with_channel(80, 24);
    server
        .app
        .terminal_runtimes
        .insert(terminal_ids[1].clone(), runtime);
    server.answer_requests_waiting_for_resume(Instant::now());
    assert!(text.try_recv().is_err());
    assert!(typed.try_recv().is_err());

    server
        .app
        .terminal_runtimes
        .get(&terminal_ids[1])
        .unwrap()
        .test_process_pty_bytes(b"\x1b[?2004h");
    let now = Instant::now();
    server.answer_requests_waiting_for_resume(now);
    assert!(text.try_recv().is_err());
    server.answer_requests_waiting_for_resume(now + Duration::from_millis(200));
    assert!(text.try_recv().unwrap().contains("\"ok\""));
    assert!(keys.try_recv().unwrap().contains("\"ok\""));
    assert_eq!(typed.try_recv().unwrap().as_ref(), b"first");
    assert_eq!(typed.try_recv().unwrap().as_ref(), b"\r");
    shutdown_test_runtimes(&mut server);
}

#[cfg(unix)]
#[tokio::test]
async fn text_for_an_agent_that_never_comes_up_is_refused_instead_of_typed_into_its_shell() {
    let (mut server, _terminal_ids) = server_with_sleeping_agents(2);
    server.render_and_stream();
    let pane_id = server.app.state.workspaces[1].tabs[0].root_pane;
    let target = server.app.public_pane_id(1, pane_id).unwrap();
    let text = send_to_sleeping_pane(
        &mut server,
        api::schema::Method::PaneSendText(api::schema::PaneSendTextParams {
            pane_id: target,
            text: "rm -rf".into(),
        }),
    );

    server.answer_requests_waiting_for_resume(Instant::now());
    assert!(text.try_recv().is_err());
    server.answer_requests_waiting_for_resume(Instant::now() + Duration::from_secs(5));
    assert!(text.try_recv().unwrap().contains("agent_not_ready"));
    shutdown_test_runtimes(&mut server);
}
