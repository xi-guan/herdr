use super::*;

#[test]
fn a_resting_unfocused_border_owes_nothing_to_the_accent() {
    for name in crate::config::THEME_NAMES {
        let p = Palette::from_name(name).expect("named theme resolves");
        let mut repainted = p.clone();
        repainted.accent = Color::Rgb(255, 0, 0);

        assert_eq!(
            border_color(None, false, &p),
            border_color(None, false, &repainted),
            "{name}: a resting unfocused border moved with the accent"
        );
        assert_eq!(
            border_color(None, true, &repainted),
            Color::Rgb(255, 0, 0),
            "{name}: the focused pane stopped showing the accent"
        );
        assert_ne!(
            border_color(Some(AgentStatus::Blocked), false, &p),
            border_color(None, false, &p),
            "{name}: a blocked pane went as quiet as one with nothing to say"
        );
    }
}

#[test]
fn an_ansi_resting_border_keeps_the_grey_the_terminal_chose() {
    let p = Palette::terminal();

    assert!(
        contrast_ratio(p.overlay0, p.panel_bg).is_none(),
        "the terminal theme stopped using ANSI slots, so this no longer tests one"
    );
    assert_eq!(border_color(None, false, &p), p.overlay0);
}

#[test]
fn the_focused_pane_owns_the_louder_border_in_every_state() {
    let mut compared = 0;

    for name in crate::config::THEME_NAMES {
        let p = Palette::from_name(name).expect("named theme resolves");
        for status in BORDER_STATES {
            let (Some(focused), Some(unfocused)) = (
                contrast_ratio(border_color(status, true, &p), p.panel_bg),
                contrast_ratio(border_color(status, false, &p), p.panel_bg),
            ) else {
                continue;
            };
            compared += 1;
            assert!(
                focused > unfocused,
                "{name}: focused {status:?} border is {focused:.2}:1 \
                     against the unfocused {unfocused:.2}:1"
            );
            assert!(
                unfocused >= FAINTEST_BORDER,
                "{name}: unfocused {status:?} border is only {unfocused:.2}:1"
            );
        }
    }

    assert!(compared > 50, "only {compared} pairs were resolvable");
}

#[test]
fn touched_cells_are_exactly_the_cells_a_pane_touches() {
    let info = PaneInfo {
        id: PaneId::from_raw(1),
        rect: Rect::new(2, 1, 4, 3),
        inner_rect: Rect::default(),
        scrollbar_rect: None,
        borders: Borders::ALL,
        is_focused: false,
    };
    for pane_gaps in [false, true] {
        let mut visited = std::collections::HashSet::new();
        for_each_touched_cell(&info, pane_gaps, |x, y| {
            visited.insert((x, y));
        });
        for x in 0..10 {
            for y in 0..8 {
                assert_eq!(
                    visited.contains(&(x, y)),
                    line_touches_pane(x, y, &info, pane_gaps),
                    "({x}, {y}) with gaps {pane_gaps}"
                );
            }
        }
    }
}

#[test]
fn an_unfocused_agent_wears_its_state_on_the_edges_it_owns() {
    let (app, buffer) =
        render_row_of_agents([AgentState::Working, AgentState::Idle, AgentState::Idle]);
    let p = &app.palette;
    let working = Some(border_color(Some(AgentStatus::Working), false, p));
    let resting = Some(border_color(None, false, p));

    assert_eq!(buffer[(0, 1)].style().fg, working);
    assert_eq!(buffer[(2, 0)].style().fg, working);
    // a shared divider goes to the later pane, and the focused pane beats both
    assert_eq!(buffer[(4, 1)].style().fg, resting);
    assert_eq!(buffer[(6, 0)].style().fg, resting);
    assert_eq!(buffer[(8, 1)].style().fg, Some(p.accent));

    let (app, buffer) =
        render_row_of_agents([AgentState::Idle, AgentState::Blocked, AgentState::Working]);
    let p = &app.palette;
    let blocked = Some(border_color(Some(AgentStatus::Blocked), false, p));
    assert_eq!(
        buffer[(0, 1)].style().fg,
        Some(border_color(None, false, p))
    );
    assert_eq!(buffer[(4, 1)].style().fg, blocked);
    assert_eq!(buffer[(6, 2)].style().fg, blocked);
    assert_eq!(
        buffer[(8, 1)].style().fg,
        Some(border_color(Some(AgentStatus::Working), true, p))
    );
}

#[test]
fn switching_into_a_finished_agent_keeps_its_colour_on_arrival() {
    let mut app = AppState::test_new();
    app.workspaces = vec![
        Workspace::test_new("elsewhere"),
        Workspace::test_new("finished"),
    ];
    app.ensure_test_terminals();
    app.active = Some(0);
    let (pane_id, _) = finished_agent_in(&mut app, 1);

    app.switch_workspace(1);

    assert_eq!(
        pane_agent_status(&app, &app.workspaces[1], pane_id),
        Some(AgentStatus::Done),
        "still wearing the colour that brought you here"
    );
}

#[test]
fn switching_to_a_finished_agents_tab_keeps_its_colour_on_arrival() {
    let mut app = AppState::test_new();
    let mut ws = Workspace::test_new("tabs");
    let finished_tab = ws.test_add_tab(Some("finished"));
    ws.switch_tab(0);
    app.workspaces = vec![ws];
    app.ensure_test_terminals();
    app.active = Some(0);
    let pane_id = app.workspaces[0].tabs[finished_tab].root_pane;
    let terminal_id = app.workspaces[0].terminal_id(pane_id).unwrap().clone();
    app.terminals.get_mut(&terminal_id).unwrap().state = AgentState::Idle;
    app.workspaces[0].pane_state_mut(pane_id).unwrap().seen = false;

    assert!(app.switch_workspace_tab(0, finished_tab));

    assert!(app.workspaces[0].pane_state(pane_id).unwrap().seen);
    assert_eq!(
        pane_agent_status(&app, &app.workspaces[0], pane_id),
        Some(AgentStatus::Done)
    );
}

#[test]
fn a_completion_keeps_its_colour_for_a_moment_after_it_is_acknowledged() {
    let mut app = AppState::test_new();
    app.workspaces = vec![Workspace::test_new("one")];
    app.ensure_test_terminals();
    app.active = Some(0);
    let (pane_id, terminal_id) = finished_agent_in(&mut app, 0);
    let status = |app: &AppState| pane_agent_status(app, &app.workspaces[0], pane_id);

    assert_eq!(
        status(&app),
        Some(AgentStatus::Done),
        "unseen before it is looked at"
    );
    assert!(app.mark_active_tab_seen());
    assert_eq!(
        status(&app),
        Some(AgentStatus::Done),
        "still wearing the colour it was reached in"
    );

    // a deadline the loop keeps asking for but nothing clears stays past and spins it
    let held_at = app.acknowledged_at[&terminal_id];
    assert!(!app.expire_acknowledged_holds(held_at));
    assert!(app.expire_acknowledged_holds(held_at + AppState::ACKNOWLEDGED_HOLD));
    assert!(app.next_acknowledged_hold_expiry().is_none());
    assert_eq!(status(&app), Some(AgentStatus::Idle));
}
