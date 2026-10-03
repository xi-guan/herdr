use super::*;

// a snapshot that moved on its own would be resent to every client on every frame
#[test]
fn snapshot_projects_stored_claude_usage_and_holds_still() {
    let (_api_tx, api_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut app = crate::app::App::new(
        &crate::config::Config::default(),
        crate::app::AppPolicy::TEST,
        None,
        api_rx,
        crate::api::EventHub::default(),
    );
    assert_eq!(snapshot(&app, "boot", 7, None, None).claude_usage, None);

    app.state.claude_seven_day_tokens = Some(31_000_000);
    let tokens_only = snapshot(&app, "boot", 7, None, None);
    assert_eq!(
        tokens_only.claude_usage,
        Some(protocol::ClientShellClaudeUsage {
            windows: Vec::new(),
            seven_day_tokens: Some(31_000_000),
        })
    );

    app.state.claude_usage = Some(crate::usage::ClaudeUsage {
        windows: vec![crate::usage::UsageWindow {
            label: "five_hour".into(),
            percent: 3,
            resets_at: Some(1_785_588_600),
        }],
    });
    let first = snapshot(&app, "boot", 7, None, None);
    assert_eq!(
        first
            .claude_usage
            .as_ref()
            .map(|usage| usage.windows.clone()),
        Some(vec![protocol::ClientShellUsageWindow {
            label: "five_hour".into(),
            percent: 3,
            resets_at: Some(1_785_588_600),
        }])
    );
    assert_eq!(snapshot(&app, "boot", 7, None, None), first);
}
