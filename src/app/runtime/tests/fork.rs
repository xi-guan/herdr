use super::*;

// retrying at the first delay forever would keep the refusal window tripped
#[test]
fn a_refused_read_is_retried_sooner_than_the_next_scheduled_one() {
    let delay = |refusals| claude_usage_retry_delay(refusals).as_secs();

    assert_eq!(delay(1), 60);
    assert_eq!(delay(2), 120);
    assert_eq!(delay(4), 300);
    // never longer than the next scheduled read, and never overflowing
    assert_eq!(delay(9), 300);
    assert_eq!(delay(u32::MAX), 300);
}

#[test]
fn the_test_policy_never_reaches_for_claude_usage() {
    let mut app = test_app();

    app.run_claude_usage_polls_if_due(Instant::now());

    assert_eq!(app.next_claude_usage_poll, None);
    assert_eq!(app.next_claude_tokens_poll, None);
}

// a deadline nobody acts on while detached would wake the loop in a spin
#[test]
fn claude_poll_deadlines_only_wake_the_loop_while_a_client_is_attached() {
    let mut app = test_app();
    let now = Instant::now();
    app.next_claude_usage_poll = Some(now + Duration::from_secs(5));
    app.next_claude_tokens_poll = Some(now + Duration::from_secs(10));

    assert_eq!(
        app.next_headless_loop_deadline_with_git_refresh(now, false, false),
        None
    );
    assert_eq!(
        app.next_headless_loop_deadline_with_git_refresh(now, false, true),
        Some(now + Duration::from_secs(5))
    );
}

#[test]
fn claude_usage_events_land_in_state_and_only_a_change_redraws() {
    let mut app = test_app();
    let usage = crate::usage::ClaudeUsage {
        windows: vec![crate::usage::UsageWindow {
            label: "five_hour".into(),
            percent: 3,
            resets_at: Some(4_000_000_000),
        }],
    };
    let read = |live| {
        AppEvent::ClaudeUsage(UsageEvent::Read {
            usage: usage.clone(),
            live,
        })
    };
    app.claude_usage_refusals = 2;

    assert!(app.handle_internal_event_with_render_impact(read(false)));
    assert_eq!(app.state.claude_usage.as_ref(), Some(&usage));
    // a stored reading is no reason to forget the endpoint just refused
    assert_eq!(app.claude_usage_refusals, 2);
    assert!(!app.handle_internal_event_with_render_impact(read(true)));
    assert_eq!(app.claude_usage_refusals, 0);

    let tokens = |tokens| AppEvent::ClaudeUsage(UsageEvent::Tokens(tokens));
    assert!(app.handle_internal_event_with_render_impact(tokens(Some(31_000_000))));
    assert_eq!(app.state.claude_seven_day_tokens, Some(31_000_000));
    assert!(!app.handle_internal_event_with_render_impact(tokens(Some(31_000_000))));
    assert!(app.handle_internal_event_with_render_impact(tokens(None)));
    assert_eq!(app.state.claude_seven_day_tokens, None);
}

#[test]
fn a_refusal_brings_the_next_usage_read_forward() {
    let mut app = test_app();
    let before = Instant::now();
    app.next_claude_usage_poll = Some(before + crate::usage::POLL_INTERVAL);

    app.handle_internal_event(AppEvent::ClaudeUsage(UsageEvent::Unavailable));

    assert_eq!(app.claude_usage_refusals, 1);
    let next = app.next_claude_usage_poll.expect("a retry is scheduled");
    assert!(next >= before + Duration::from_secs(60));
    assert!(next < before + crate::usage::POLL_INTERVAL);
}
