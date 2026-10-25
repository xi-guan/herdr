use super::*;

#[test]
fn output_changed_emits_on_new_revision_and_coalesces() {
    let mut subscription = output_subscription(&[("pane_1", 2)]);
    assert!(subscription
        .events_from_revisions(vec![content_revision("pane_1", 2)])
        .is_empty());
    // 2 → 6 in one tick still yields a single event at the latest revision
    let events = subscription.events_from_revisions(vec![content_revision("pane_1", 6)]);
    assert_eq!(emitted_panes(events), [("pane_1".into(), 6)]);
    assert!(subscription
        .events_from_revisions(vec![content_revision("pane_1", 6)])
        .is_empty());
}

#[test]
fn output_changed_emits_every_changed_pane_so_a_busy_pane_cannot_starve_others() {
    let mut subscription = output_subscription(&[("pane_a", 0), ("pane_b", 0)]);
    let first = subscription.events_from_revisions(vec![
        content_revision("pane_a", 2),
        content_revision("pane_b", 2),
    ]);
    assert_eq!(
        emitted_panes(first),
        [("pane_a".into(), 2), ("pane_b".into(), 2)]
    );
    let second = subscription.events_from_revisions(vec![
        content_revision("pane_a", 4),
        content_revision("pane_b", 2),
    ]);
    assert_eq!(emitted_panes(second), [("pane_a".into(), 4)]);
    // pane_a keeps writing, yet pane_b's change goes out in the tick it lands
    let third = subscription.events_from_revisions(vec![
        content_revision("pane_a", 6),
        content_revision("pane_b", 4),
    ]);
    assert_eq!(
        emitted_panes(third),
        [("pane_a".into(), 6), ("pane_b".into(), 4)]
    );
}

#[test]
fn output_changed_baselines_new_panes_and_drops_closed_ones() {
    let mut subscription = output_subscription(&[("pane_a", 2)]);
    // a pane appearing mid-subscription is not output
    assert!(subscription
        .events_from_revisions(vec![
            content_revision("pane_a", 2),
            content_revision("pane_b", 8),
        ])
        .is_empty());
    // …but its next write is
    let events = subscription.events_from_revisions(vec![
        content_revision("pane_a", 2),
        content_revision("pane_b", 10),
    ]);
    assert_eq!(emitted_panes(events), [("pane_b".into(), 10)]);
    // a closed pane forgets its revision, so a reused id starts clean
    assert!(subscription
        .events_from_revisions(vec![content_revision("pane_a", 2)])
        .is_empty());
    assert!(!subscription.last.contains_key("pane_b"));
}

#[test]
fn all_panes_agent_status_rejects_a_status_filter() {
    let event_hub = EventHub::default();
    let (api_tx, _api_rx) = tokio::sync::mpsc::unbounded_channel();
    let Err(error) = ActiveSubscription::new(
        Subscription::PaneAgentStatusChanged {
            pane_id: None,
            agent_status: Some(AgentStatus::Working),
        },
        "test",
        0,
        &api_tx,
        &event_hub,
        event_hub.current_sequence(),
    ) else {
        panic!("a status filter without pane_id must be rejected");
    };
    assert_eq!(error.error.code, "invalid_params");
}
