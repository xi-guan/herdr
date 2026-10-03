use super::*;

#[test]
fn output_changed_subscription_event_round_trips() {
    let event = SubscriptionEventEnvelope {
        event: SubscriptionEventKind::OutputChanged,
        data: SubscriptionEventData::OutputChanged(PaneOutputChangedEvent {
            pane_id: "p_1_1".into(),
            workspace_id: "w_1".into(),
            revision: 9,
        }),
    };
    let value = serde_json::to_value(&event).unwrap();
    assert_eq!(value["event"], "pane.output_changed");
    assert_eq!(value["data"]["revision"], 9);
    let back: SubscriptionEventEnvelope = serde_json::from_value(value).unwrap();
    assert_eq!(back, event);
}
