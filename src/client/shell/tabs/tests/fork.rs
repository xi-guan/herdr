use super::*;

#[test]
fn a_lone_numbered_tab_leaves_the_bar_to_the_plus() {
    let mut projected = crate::client::shell::tests::snapshot();
    let mut hits = ShellHitMap::default();

    let row = render_bar(&projected, &mut hits, 30);

    assert_eq!(row.trim(), "+", "bar row: {row:?}");
    // no chip means no way to click one, so the hit area has to go with it
    assert!(hits.tabs.is_empty());

    // a name is different: you gave it one for a reason
    projected.tabs[0].label = "logs".into();
    projected.tabs[0].custom_label = true;
    let mut hits = ShellHitMap::default();

    assert!(render_bar(&projected, &mut hits, 30).contains("logs"));
}

// the inactive chip is the one that broke: muted ink with DIM on a surface the theme left unset
#[test]
fn every_tab_stays_legible_on_its_own_chip() {
    const INK_FLOOR: f32 = 2.5;
    const CHIP_FLOOR: f32 = 1.1;
    let mut checked = 0;

    for name in crate::config::THEME_NAMES {
        let p = crate::app::state::Palette::from_name(name).expect("named theme resolves");
        for custom_label in [true, false] {
            for focused in [true, false] {
                let style = tab_chip_style(focused, custom_label, tab_chip_bg(&p), &p);
                let (Some(ink), Some(chip)) = (style.fg, style.bg) else {
                    panic!("{name}: a tab always sets both colours");
                };
                assert!(!style.add_modifier.contains(Modifier::DIM));
                if let Some(ratio) = crate::color::contrast_ratio(ink, chip) {
                    checked += 1;
                    assert!(
                        ratio >= INK_FLOOR,
                        "{name}: focused={focused} named={custom_label} label is {ratio:.2}:1"
                    );
                }
                // without separation from the bar the tab has no edges and reads as loose text
                if let Some(ratio) = crate::color::contrast_ratio(chip, p.panel_bg) {
                    assert!(
                        ratio >= CHIP_FLOOR,
                        "{name}: chip on the bar is {ratio:.2}:1"
                    );
                }
            }
        }
    }

    assert!(checked > 50, "only {checked} pairs were resolvable");
}

#[test]
fn a_reset_is_worded_at_the_precision_the_wait_deserves() {
    assert_eq!(reset_label(22 * 60), "22m");
    assert_eq!(reset_label(0), "0m");
    assert_eq!(reset_label(3 * 3600 + 40 * 60), "3h");
    // a weekly window too: hours are the one unit, however many there are
    assert_eq!(reset_label(3 * 86_400), "72h");
}

// the bar has no clock of its own, so it repaints exactly when the wording would move
#[test]
fn a_countdown_repaints_the_moment_its_wording_would_change() {
    for left in [
        0u64,
        59,
        60,
        61,
        22 * 60,
        3599,
        3600,
        3601,
        13_200,
        3 * 86_400,
    ] {
        let wait = reset_label_changes_in(left);
        assert_eq!(reset_label(left - (wait - 1)), reset_label(left), "{left}");
        assert!(
            left < wait || reset_label(left - wait) != reset_label(left),
            "{left}"
        );
    }
}

// a wrapped-around number would read as a full window ahead of you
#[test]
fn a_window_that_already_reset_reports_nothing() {
    let now = NOON as i64;

    assert_eq!(resets_in(now - 60, NOON), None);
    assert_eq!(resets_in(now + 22 * 60, NOON), Some(22 * 60));
}

// the endpoint stamps windows that reset together apart, and each printed its own countdown
#[test]
fn windows_that_reset_together_share_one_countdown() {
    let now = NOON as i64;
    let windows = vec![
        window("session", 4, Some(now + 3 * 3600)),
        window("weekly_all", 10, Some(now + 3 * 86_400)),
        window("Fable", 2, Some(now + 3 * 86_400 + 1)),
    ];

    let groups = usage_groups(&windows, NOON);

    assert_eq!(groups.len(), 2, "the weeklies belong together");
    assert_eq!(groups[0].1.as_deref(), Some("3h"));
    assert_eq!(groups[1].0.len(), 2);
    assert_eq!(groups[1].1.as_deref(), Some("72h"));
    // the endpoint capitalises a model name; nothing else on the bar is
    assert_eq!(usage_window_label(&groups[1].0[1].label), "fable");
}

#[test]
fn a_window_without_a_reset_stands_on_its_own() {
    let windows = vec![window("session", 4, None), window("weekly_all", 10, None)];

    let groups = usage_groups(&windows, NOON);

    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|(_, reset)| reset.is_none()));
}

#[test]
fn the_plain_windows_get_the_short_names() {
    assert_eq!(usage_window_label("session"), "5h");
    assert_eq!(usage_window_label("weekly_all"), "week");
    assert_eq!(usage_window_label("weekly_scoped"), "weekly_scoped");
}

#[test]
fn a_token_count_keeps_three_figures_and_no_more() {
    assert_eq!(compact_tokens(0), "0");
    assert_eq!(compact_tokens(999), "999");
    assert_eq!(compact_tokens(12_300), "12.3k");
    assert_eq!(compact_tokens(83_167_217), "83.2M");
    assert_eq!(compact_tokens(5_809_127_363), "5.8B");
}

#[test]
fn a_usage_window_only_takes_a_colour_once_it_is_nearly_spent() {
    let p = crate::app::state::Palette::from_name("catppuccin").expect("theme resolves");

    assert_eq!(usage_percent_color(3, &p), p.overlay0);
    assert_eq!(usage_percent_color(74, &p), p.overlay0);
    assert_eq!(usage_percent_color(75, &p), p.peach);
    assert_eq!(usage_percent_color(89, &p), p.peach);
    assert_eq!(usage_percent_color(90, &p), p.red);
    assert_eq!(usage_percent_color(95, &p), p.red);
}
