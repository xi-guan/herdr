use super::*;
use crate::api::schema::Method;
use crate::protocol::{ClientShellAgent, ClientShellHiddenWorkspace};
use crossterm::event::{MouseButton, MouseEventKind};

const GROUPS: &str = r#"[
    {"name": "work", "icon": "briefcase", "folders": ["/repo/work"]},
    {"name": "homelab", "icon": "server", "folders": ["/repo/lab"]}
]"#;

fn space(id: &str, number: usize, cwd: &str, focused: bool) -> ClientShellWorkspace {
    let mut workspace = snapshot().workspaces[0].clone();
    workspace.workspace_id = id.into();
    workspace.number = number;
    workspace.label = id.replace("ws_", "space-");
    workspace.identity_cwd = Some(cwd.into());
    workspace.focused = focused;
    workspace
}

fn grouped_snapshot(focused: &str) -> ClientShellSnapshot {
    let mut projected = snapshot();
    projected.workspaces = vec![
        space("ws_1", 1, "/repo/work/alpha", focused == "ws_1"),
        space("ws_2", 2, "/repo/elsewhere/beta", focused == "ws_2"),
        space("ws_3", 3, "/repo/work/gamma", focused == "ws_3"),
    ];
    projected.focused_workspace_id = Some(focused.into());
    projected
}

fn grouped_config() -> ClientShellConfig {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.mobile_width_threshold = 0;
    config.workspace_groups = crate::client::shell::workspace_groups::WorkspaceGroups::parse(
        GROUPS.as_bytes(),
        std::path::Path::new("/home"),
    )
    .unwrap();
    config
}

fn grouped_shell(projected: ClientShellSnapshot) -> ClientShellState {
    grouped_shell_from(grouped_config(), projected)
}

fn grouped_shell_from(
    config: ClientShellConfig,
    projected: ClientShellSnapshot,
) -> ClientShellState {
    let mut state = ClientShellState::new(config);
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    state.compose(140, 20).expect("shell frame");
    state
}

fn listed_spaces(state: &mut ClientShellState) -> Vec<String> {
    state.compose(140, 20).expect("shell frame");
    state
        .hits
        .workspaces
        .iter()
        .map(|hit| hit.workspace_id.clone())
        .collect()
}

fn group_chip(state: &ClientShellState, name: &str) -> Rect {
    state
        .hits
        .workspace_groups
        .iter()
        .find(|(_, group)| group.as_deref().unwrap_or("all") == name)
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("no {name} chip in {:?}", state.hits.workspace_groups))
}

fn click_group(state: &mut ClientShellState, name: &str) -> ClientShellInput {
    let rect = group_chip(state, name);
    state.handle_raw_events(vec![crate::raw_input::RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::empty(),
    })])
}

fn focus_request(outcome: &ClientShellInput) -> Option<&str> {
    outcome.actions.iter().find_map(|action| match action {
        ClientShellAction::Endpoint { request, .. } => match &request.method {
            Method::WorkspaceFocus(target) => Some(target.workspace_id.as_str()),
            _ => None,
        },
        _ => None,
    })
}

fn bar_row(state: &mut ClientShellState) -> String {
    let frame = state.compose(140, 20).expect("shell frame");
    frame_rows(&frame)[0].trim_end().to_owned()
}

#[test]
fn the_bar_names_each_group_with_its_mark_then_other_and_ends_with_all() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    let row = bar_row(&mut state);

    assert!(
        row.ends_with(" \u{f0b1} work   \u{f233} homelab   \u{f0c16} other   \u{f009} all"),
        "bar row: {row:?}"
    );
    let groups = state
        .hits
        .workspace_groups
        .iter()
        .map(|(_, group)| group.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(groups, [Some("work"), Some("homelab"), Some("other"), None]);
}

#[test]
fn a_held_groups_mark_takes_the_groups_colour() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    let frame = state.compose(140, 20).expect("shell frame");
    let buffer = frame.to_ratatui_buffer().expect("frame should reconstruct");
    let bar = Rect::new(0, 0, 140, 1);

    let work = cell_symbol_position(&frame, bar, "\u{f0b1} work");
    let homelab = cell_symbol_position(&frame, bar, "\u{f233} homelab");

    assert_eq!(buffer[work].fg, state.config.palette.blue);
    assert_ne!(buffer[homelab].fg, state.config.palette.green);
}

#[test]
fn groups_sit_left_of_the_usage_figure() {
    let mut projected = grouped_snapshot("ws_1");
    projected.claude_usage = Some(crate::protocol::ClientShellClaudeUsage {
        windows: vec![crate::protocol::ClientShellUsageWindow {
            label: "weekly_all".into(),
            percent: 6,
            resets_at: None,
        }],
        seven_day_tokens: None,
    });
    let mut state = grouped_shell(projected);

    let row = bar_row(&mut state);

    assert!(
        row.ends_with(" \u{f009} all  \u{f51b}   6%"),
        "bar row: {row:?}"
    );
}

#[test]
fn all_is_shown_by_default_and_stays_while_focus_moves() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    assert_eq!(state.workspace_group, None);
    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_2", "ws_3"]);

    state.set_snapshot(Box::new(grouped_snapshot("ws_2")));

    assert_eq!(state.workspace_group, None);
    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_2", "ws_3"]);
}

#[test]
fn clicking_a_group_lists_only_its_spaces() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    click_group(&mut state, "work");

    assert_eq!(state.workspace_group.as_deref(), Some("work"));
    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_3"]);
}

#[test]
fn clicking_all_lists_every_space_without_moving_focus() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    click_group(&mut state, "work");
    state.compose(140, 20).expect("shell frame");

    let outcome = click_group(&mut state, "all");

    assert!(outcome.repaint);
    assert_eq!(focus_request(&outcome), None);
    assert_eq!(state.workspace_group, None);
    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_2", "ws_3"]);
}

#[test]
fn space_rows_carry_their_groups_badge_in_place_of_a_number() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    let frame = state.compose(140, 20).expect("shell frame");
    let rows = frame_rows(&frame);
    let row_of = |label: &str| {
        rows.iter()
            .find(|row| row.contains(label))
            .unwrap_or_else(|| panic!("no {label} row in {rows:?}"))
            .clone()
    };

    assert!(row_of("space-1").contains(" \u{f0b1} ┃"));
    assert!(row_of("space-2").contains(" \u{f0c16}  │"));
    assert!(!rows.iter().any(|row| row.contains('\u{2460}')));
    assert!(!rows.iter().any(|row| row.contains('\u{e0b6}')));
}

#[test]
fn a_space_a_board_task_opened_sits_in_the_board_group_whatever_its_folder() {
    let mut projected = grouped_snapshot("ws_1");
    projected.workspaces[2].tokens = vec![("board".into(), "task-7".into())];
    let mut state = grouped_shell(projected);

    let row = bar_row(&mut state);
    let frame = state.compose(140, 20).expect("shell frame");
    let rows = frame_rows(&frame);

    assert!(
        row.ends_with(
            " \u{f0b1} work   \u{f233} homelab   \u{f0ae} board   \u{f0c16} other   \u{f009} all"
        ),
        "bar row: {row:?}"
    );
    assert!(rows
        .iter()
        .any(|row| row.contains("space-3") && row.contains(" \u{f0ae} ")));
    click_group(&mut state, "board");
    assert_eq!(listed_spaces(&mut state), ["ws_3"]);
}

#[test]
fn picking_a_space_by_key_shows_the_numbers_again() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    state.mode = ClientShellMode::Navigate;

    let frame = state.compose(140, 20).expect("shell frame");
    let rows = frame_rows(&frame);

    assert!(rows.iter().any(|row| row.contains('\u{2460}')));
    assert!(!rows.iter().skip(1).any(|row| row.contains('\u{f0b1}')));
}

#[test]
fn clicking_a_group_shows_it_and_focuses_its_first_space() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    let outcome = click_group(&mut state, "other");

    assert_eq!(focus_request(&outcome), Some("ws_2"));
    assert_eq!(listed_spaces(&mut state), ["ws_2"]);
}

#[test]
fn coming_back_to_a_group_returns_to_the_space_last_used_there() {
    let mut state = grouped_shell(grouped_snapshot("ws_3"));
    click_group(&mut state, "work");
    state.set_snapshot(Box::new(grouped_snapshot("ws_2")));
    assert_eq!(state.workspace_group.as_deref(), Some("other"));
    state.compose(140, 20).expect("shell frame");

    let outcome = click_group(&mut state, "work");

    assert_eq!(focus_request(&outcome), Some("ws_3"));
}

fn sent(outcome: &ClientShellInput) -> Vec<(&'static str, &str)> {
    outcome
        .actions
        .iter()
        .filter_map(|action| match action {
            ClientShellAction::Endpoint { request, .. } => match &request.method {
                Method::WorkspaceFocus(target) => Some(("focus", target.workspace_id.as_str())),
                Method::WorkspaceClose(params) => Some(("close", params.workspace_id.as_str())),
                Method::WorkspaceHide(target) => Some(("hide", target.workspace_id.as_str())),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn closing_the_focused_space_hands_focus_to_a_neighbour_in_the_shown_group() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    click_group(&mut state, "work");
    let mut outcome = ClientShellInput::default();

    state.request_workspace_close("ws_1".into(), None, &mut outcome);
    state.accept_close_confirmation(&mut outcome);

    assert_eq!(sent(&outcome), [("focus", "ws_3"), ("close", "ws_1")]);
}

#[test]
fn hiding_the_focused_space_hands_focus_to_a_neighbour_in_the_shown_group() {
    let mut state = grouped_shell(grouped_snapshot("ws_3"));
    click_group(&mut state, "work");
    let mut outcome = ClientShellInput::default();

    state.request_workspace_hide("ws_3".into(), &mut outcome);

    assert_eq!(sent(&outcome), [("focus", "ws_1"), ("hide", "ws_3")]);
}

#[test]
fn closing_leaves_focus_to_the_server_when_all_is_shown_or_the_group_empties() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    let mut outcome = ClientShellInput::default();
    state.request_workspace_hide("ws_1".into(), &mut outcome);
    assert_eq!(sent(&outcome), [("hide", "ws_1")]);

    let mut state = grouped_shell(grouped_snapshot("ws_2"));
    click_group(&mut state, "other");
    let mut outcome = ClientShellInput::default();
    state.request_workspace_hide("ws_2".into(), &mut outcome);
    assert_eq!(sent(&outcome), [("hide", "ws_2")]);
}

#[test]
fn a_group_without_open_spaces_can_be_shown_without_moving_focus() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    let outcome = click_group(&mut state, "homelab");

    assert!(outcome.repaint);
    assert_eq!(focus_request(&outcome), None);
    assert_eq!(state.workspace_group.as_deref(), Some("homelab"));
    assert!(listed_spaces(&mut state).is_empty());
}

#[test]
fn keys_switch_spaces_within_the_shown_group() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    click_group(&mut state, "work");
    let entries = state
        .navigation_workspace_entries(state.snapshot.as_deref().unwrap())
        .iter()
        .map(|entry| entry.index)
        .collect::<Vec<_>>();

    assert_eq!(entries, [0, 2]);
}

fn agent(pane: &str, workspace: &str) -> ClientShellAgent {
    ClientShellAgent {
        pane_id: pane.into(),
        workspace_id: workspace.into(),
        tab_id: "tab_1".into(),
        name: None,
        display_agent: Some("claude".into()),
        agent: Some("claude".into()),
        title: None,
        terminal_title: None,
        terminal_title_stripped: None,
        agent_status: AgentStatus::Idle,
        state_change_seq: 0,
        state_labels: Vec::new(),
        tokens: Vec::new(),
        focused: false,
    }
}

#[test]
fn agent_keys_step_through_the_shown_groups_agents_only() {
    let mut projected = grouped_snapshot("ws_1");
    projected.agents = vec![agent("pane_a", "ws_1"), agent("pane_b", "ws_2")];
    let mut state = grouped_shell(projected);
    click_group(&mut state, "work");

    let agents = state.group_agent_pane_ids(state.snapshot.as_deref().expect("snapshot"));

    assert_eq!(agents, ["pane_a"]);
}

#[test]
fn a_linked_worktree_is_grouped_with_the_checkout_it_hangs_under() {
    let mut projected = grouped_snapshot("ws_1");
    let worktree = |linked| {
        Some(ClientShellWorktree {
            key: "repo".into(),
            label: "repo".into(),
            is_linked_worktree: linked,
        })
    };
    projected.workspaces[0].worktree = worktree(false);
    projected.workspaces[1].worktree = worktree(true);
    let mut state = grouped_shell(projected);

    click_group(&mut state, "work");

    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_2", "ws_3"]);
    assert!(state
        .hits
        .workspace_groups
        .iter()
        .all(|(_, group)| group.as_deref() != Some("other")));
}

#[test]
fn the_shown_group_outlives_a_client_restart() {
    let path = std::env::temp_dir().join(format!("herdr-shown-group-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let start = |focused: &str| {
        grouped_shell_from(
            grouped_config().with_preferences_path(path.clone()),
            grouped_snapshot(focused),
        )
    };
    click_group(&mut start("ws_1"), "work");

    let mut restarted = start("ws_1");
    assert_eq!(restarted.workspace_group.as_deref(), Some("work"));
    assert_eq!(listed_spaces(&mut restarted), ["ws_1", "ws_3"]);
    assert_eq!(start("ws_2").workspace_group.as_deref(), Some("other"));

    click_group(&mut restarted, "all");
    assert_eq!(start("ws_1").workspace_group, None);
    std::fs::remove_file(path).expect("remove preferences");
}

#[test]
fn moving_the_focused_space_into_another_group_follows_it() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    click_group(&mut state, "work");
    let mut moved = grouped_snapshot("ws_1");
    moved.workspaces[0].identity_cwd = Some("/repo/lab/alpha".into());

    state.set_snapshot(Box::new(moved));

    assert_eq!(state.workspace_group.as_deref(), Some("homelab"));
}

#[test]
fn the_collapsed_sidebar_lists_only_the_shown_group() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));
    click_group(&mut state, "work");
    state.sidebar_collapsed = true;

    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_3"]);
}

#[test]
fn a_narrow_bar_keeps_every_group_as_its_mark_alone() {
    let mut state = grouped_shell(grouped_snapshot("ws_1"));

    let frame = state.compose(55, 20).expect("shell frame");
    let row = frame_rows(&frame)[0].clone();

    assert!(!row.contains(" work "), "bar row: {row:?}");
    assert!(row.contains(" \u{f0b1} "), "bar row: {row:?}");
    assert_eq!(state.hits.workspace_groups.len(), 4);
    assert!(state
        .hits
        .workspace_groups
        .iter()
        .all(|(rect, _)| rect.width == 3));
}

#[test]
fn a_badge_widens_for_a_wide_first_letter() {
    let groups = crate::client::shell::workspace_groups::WorkspaceGroups::parse(
        r#"[{"name": "工作"}, {"name": "work", "icon": "briefcase"}]"#.as_bytes(),
        std::path::Path::new("/home"),
    )
    .unwrap();

    assert_eq!(
        crate::client::shell::workspace_groups::badge_width(&groups),
        3
    );
}

#[test]
fn the_agents_view_lists_only_the_shown_groups_agents() {
    let mut projected = grouped_snapshot("ws_1");
    projected.agents = vec![agent("pane_a", "ws_1"), agent("pane_b", "ws_2")];
    let mut state = grouped_shell(projected);
    click_group(&mut state, "work");
    state.sidebar_view = preferences::SidebarView::Agents;

    state.compose(140, 20).expect("shell frame");

    let listed = state
        .hits
        .agents
        .iter()
        .map(|(_, pane)| pane.as_str())
        .collect::<Vec<_>>();
    assert_eq!(listed, ["pane_a"]);
}

#[test]
fn the_hidden_view_lists_only_the_shown_groups_spaces() {
    let mut projected = grouped_snapshot("ws_1");
    projected.hidden_workspaces = vec![
        ClientShellHiddenWorkspace {
            workspace_id: "ws_8".into(),
            label: "away-work".into(),
            cwd: "/repo/work/away".into(),
        },
        ClientShellHiddenWorkspace {
            workspace_id: "ws_9".into(),
            label: "away-lab".into(),
            cwd: "/repo/lab/away".into(),
        },
    ];
    let mut state = grouped_shell(projected);
    click_group(&mut state, "work");
    state.sidebar_view = preferences::SidebarView::Hidden;

    state.compose(140, 20).expect("shell frame");
    let listed = state
        .hits
        .hidden_workspaces
        .iter()
        .map(|(_, id)| id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(listed, ["ws_8"]);

    click_group(&mut state, "homelab");
    state.compose(140, 20).expect("shell frame");
    let listed = state
        .hits
        .hidden_workspaces
        .iter()
        .map(|(_, id)| id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(listed, ["ws_9"]);
}

#[test]
fn without_groups_the_bar_and_sidebar_are_unchanged() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.mobile_width_threshold = 0;
    let mut state = ClientShellState::new(config);
    state.set_snapshot(Box::new(grouped_snapshot("ws_1")));
    state.set_pane_surface(surface());

    assert_eq!(listed_spaces(&mut state), ["ws_1", "ws_2", "ws_3"]);
    assert!(state.hits.workspace_groups.is_empty());
}
