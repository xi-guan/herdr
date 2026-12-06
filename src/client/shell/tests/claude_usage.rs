use super::*;
use crate::protocol::{
    ClientShellClaudeUsage, ClientShellTabStatusSegment, ClientShellUsageWindow,
};
use crossterm::event::{MouseButton, MouseEventKind};

// the render path reads the wall clock, so a reset has to outlive the test suite itself
const FAR_FUTURE: i64 = 4_910_000_000;

fn window(label: &str, percent: u8, resets_at: Option<i64>) -> ClientShellUsageWindow {
    ClientShellUsageWindow {
        label: label.to_owned(),
        percent,
        resets_at,
    }
}

fn with_usage(
    windows: Vec<ClientShellUsageWindow>,
    seven_day_tokens: Option<u64>,
) -> ClientShellSnapshot {
    let mut projected = snapshot();
    projected.claude_usage = Some(ClientShellClaudeUsage {
        windows,
        seven_day_tokens,
    });
    projected
}

fn shell_with(projected: ClientShellSnapshot) -> ClientShellState {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.mobile_width_threshold = 0;
    let mut state = ClientShellState::new(config);
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    state
}

fn bar_row(state: &mut ClientShellState, cols: u16) -> String {
    let frame = state.compose(cols, 20).expect("tab bar frame");
    frame_rows(&frame)[0].trim_end().to_owned()
}

fn screen(state: &mut ClientShellState, cols: u16) -> String {
    let frame = state.compose(cols, 20).expect("shell frame");
    frame_rows(&frame).join("\n")
}

fn click(state: &mut ClientShellState, rect: Rect) -> ClientShellInput {
    state.handle_raw_events(vec![crate::raw_input::RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::empty(),
    })])
}

fn open_details(state: &mut ClientShellState, cols: u16) -> String {
    bar_row(state, cols);
    let usage = state.hits.claude_usage;
    assert_ne!(usage, Rect::default(), "the usage figure is drawn");
    assert!(click(state, usage).repaint);
    screen(state, cols)
}

fn plain_windows() -> Vec<ClientShellUsageWindow> {
    vec![window("session", 3, None), window("weekly_all", 6, None)]
}

#[test]
fn the_bar_carries_only_the_weeks_percent_beside_the_mark() {
    let mut state = shell_with(with_usage(plain_windows(), Some(31_000_000)));

    let row = bar_row(&mut state, 106);

    assert!(row.ends_with("\u{f51b}   6%"), "bar row: {row:?}");
    assert!(
        !row.contains("5h") && !row.contains("7d"),
        "bar row: {row:?}"
    );
}

#[test]
fn the_percent_holds_its_width_so_what_sits_left_of_it_stays_put() {
    let drawn_at = |percent| {
        let mut state = shell_with(with_usage(vec![window("weekly_all", percent, None)], None));
        bar_row(&mut state, 106);
        state.hits.claude_usage
    };

    assert_eq!(drawn_at(5), drawn_at(100));
}

#[test]
fn without_a_week_window_the_bar_shows_the_fullest_one() {
    let mut state = shell_with(with_usage(
        vec![window("session", 41, None), window("Fable", 7, None)],
        None,
    ));

    assert!(bar_row(&mut state, 106).ends_with("\u{f51b}  41%"));
}

#[test]
fn clicking_the_figure_opens_the_details_and_another_click_closes_them() {
    let mut state = shell_with(with_usage(plain_windows(), Some(31_000_000)));

    let text = open_details(&mut state, 106);

    assert!(text.contains("5h 3%"), "{text}");
    assert!(text.contains("week 6%"), "{text}");
    assert!(text.contains("7d 31.0M"), "{text}");
    let usage = state.hits.claude_usage;
    click(&mut state, usage);
    assert!(state.overlay.is_none());
    assert!(!screen(&mut state, 106).contains("7d 31.0M"));
}

#[test]
fn a_whole_click_on_the_figure_leaves_the_details_open() {
    let mut state = shell_with(with_usage(plain_windows(), None));
    bar_row(&mut state, 106);
    let usage = state.hits.claude_usage;
    let at = |kind| {
        crate::raw_input::RawInputEvent::Mouse(MouseEvent {
            kind,
            column: usage.x,
            row: usage.y,
            modifiers: KeyModifiers::empty(),
        })
    };

    state.handle_raw_events(vec![
        at(MouseEventKind::Down(MouseButton::Left)),
        at(MouseEventKind::Up(MouseButton::Left)),
    ]);

    assert!(matches!(
        state.overlay,
        Some(ClientShellOverlay::UsageDetails)
    ));
    assert!(screen(&mut state, 106).contains("week 6%"));
}

#[test]
fn details_that_can_no_longer_be_drawn_let_the_next_key_through() {
    let mut state = shell_with(with_usage(plain_windows(), None));
    open_details(&mut state, 106);
    let mut projected = state.snapshot.as_deref().expect("snapshot").clone();
    projected.claude_usage = None;
    state.set_snapshot(Box::new(projected));
    screen(&mut state, 106);

    let outcome = state.handle_input_bytes(b"x");

    assert!(state.overlay.is_none());
    assert!(!outcome.requests.is_empty());
}

#[test]
fn a_key_closes_the_details() {
    let mut state = shell_with(with_usage(plain_windows(), None));
    open_details(&mut state, 106);

    let outcome = state.handle_input_bytes(b"x");

    assert!(outcome.repaint);
    assert!(state.overlay.is_none());
}

// without the comma the countdown ran straight into the last percentage
#[test]
fn a_countdown_joins_its_group_on_a_comma() {
    let mut state = shell_with(with_usage(
        vec![
            window("weekly_all", 24, Some(FAR_FUTURE)),
            window("Fable", 7, Some(FAR_FUTURE)),
        ],
        None,
    ));

    let text = open_details(&mut state, 106);

    assert!(text.contains("week 24%, fable 7%, "), "{text}");
    assert!(text.contains("h \u{f017}"), "{text}");
}

// the old bar drew over the configured status; the two now share the end of the bar
#[test]
fn usage_stays_clear_of_the_configured_status() {
    let mut projected = with_usage(plain_windows(), None);
    projected.tab_bar_right = vec![ClientShellTabStatusSegment {
        text: "host".into(),
        accent: false,
    }];
    let mut state = shell_with(projected);

    let row = bar_row(&mut state, 106);

    assert!(row.ends_with("   6% host"), "bar row: {row:?}");
}

// dropping the figures is the only answer that does not push a tab off the edge
#[test]
fn usage_gives_way_rather_than_crowding_the_tabs() {
    let mut projected = with_usage(vec![window("session", 3, Some(FAR_FUTURE))], None);
    // a named tab, because a lone numbered one draws no chip to crowd
    projected.tabs[0].label = "one".into();
    projected.tabs[0].custom_label = true;
    let mut state = shell_with(projected);

    let row = bar_row(&mut state, 40);

    assert_eq!(state.hits.tabs.len(), 1, "the tab bar is still drawn");
    assert!(!row.contains('%'), "bar row: {row:?}");
    assert_eq!(state.hits.claude_usage, Rect::default());
    // and a segment nobody sees asks for no repaints
    assert_eq!(state.hits.claude_usage_repaint_at, None);
}

// the client has no once-a-minute repaint, so the open details ask for one when a countdown's wording moves
#[test]
fn the_countdown_repaints_only_when_its_wording_would_change() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after the epoch")
        .as_secs();
    // reads "2h" until fewer than two whole hours are left
    let resets_at = now as i64 + 2 * 3600 + 30;
    let mut state = shell_with(with_usage(
        vec![window("session", 3, Some(resets_at))],
        None,
    ));

    bar_row(&mut state, 106);
    assert_eq!(state.hits.claude_usage_repaint_at, None);
    let text = open_details(&mut state, 106);

    assert!(text.contains("5h 3%, 2h \u{f017}"), "{text}");
    let at = |secs: i64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64);
    let change = resets_at - 2 * 3600 + 1;
    assert_eq!(state.hits.claude_usage_repaint_at, Some(at(change)));
    assert!(!state.tick_claude_usage_countdown(at(change - 1)));
    assert!(state.tick_claude_usage_countdown(at(change)));
    // once: the compose it asks for works out the next one
    assert!(!state.tick_claude_usage_countdown(at(change)));
}

#[test]
fn details_without_a_reset_ask_for_no_repaints() {
    let mut state = shell_with(with_usage(plain_windows(), Some(31_000_000)));

    assert!(open_details(&mut state, 106).contains("5h 3%"));
    assert_eq!(state.hits.claude_usage_repaint_at, None);
}

// the token figure alone is not worth a segment; the windows are what it sits beside
#[test]
fn a_tally_without_windows_draws_nothing() {
    let mut state = shell_with(with_usage(Vec::new(), Some(31_000_000)));

    assert!(!bar_row(&mut state, 106).contains('\u{f51b}'));
    assert_eq!(state.hits.claude_usage, Rect::default());
}
