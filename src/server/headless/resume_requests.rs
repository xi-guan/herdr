use super::*;

const RESUME_POLL_INTERVAL: Duration = Duration::from_millis(50);
const DRAW_TIME_AFTER_TAKING_INPUT: Duration = Duration::from_millis(200);
const RESUME_ANSWER_LIMIT: Duration = Duration::from_secs(4);

pub(super) struct RequestWaitingForResume {
    terminal_id: crate::terminal::TerminalId,
    deadline: Instant,
    takes_input_since: Option<Instant>,
    msg: api::ApiRequestMessage,
}

impl HeadlessServer {
    pub(super) fn sync_viewed_tabs(&mut self) {
        self.app.viewed_tabs = self
            .clients
            .iter()
            .filter(|(_, client)| client.is_active_shell_client() && client.writer.is_some())
            .filter_map(|(&client_id, _)| self.shell_target_for_client(client_id))
            .collect();
    }

    pub(super) fn hold_request_for_sleeping_agent(
        &mut self,
        msg: api::ApiRequestMessage,
    ) -> Option<api::ApiRequestMessage> {
        if self.requests_waiting_for_resume.is_empty() && !self.app.has_pending_agent_resumes() {
            return Some(msg);
        }
        let Some(target) = self.pane_read_or_typed_into(&msg.request.method) else {
            return Some(msg);
        };
        let Some(terminal_id) = self.terminal_id_by_string(&target.terminal_id) else {
            return Some(msg);
        };
        let already_waking = self
            .requests_waiting_for_resume
            .iter()
            .any(|waiting| waiting.terminal_id == terminal_id);
        if !already_waking && !self.app.wake_sleeping_agent(&terminal_id, &target) {
            return Some(msg);
        }
        self.requests_waiting_for_resume
            .push(RequestWaitingForResume {
                terminal_id,
                deadline: Instant::now() + RESUME_ANSWER_LIMIT,
                takes_input_since: None,
                msg,
            });
        None
    }

    pub(super) fn answer_requests_waiting_for_resume(&mut self, now: Instant) -> bool {
        let mut ready = Vec::new();
        for mut waiting in std::mem::take(&mut self.requests_waiting_for_resume) {
            if waiting.takes_input_since.is_none()
                && self.app.resumed_agent_takes_input(&waiting.terminal_id)
            {
                waiting.takes_input_since = Some(now);
            }
            let drawn = waiting
                .takes_input_since
                .is_some_and(|since| now >= since + DRAW_TIME_AFTER_TAKING_INPUT);
            if drawn || now >= waiting.deadline {
                ready.push(waiting);
            } else {
                self.requests_waiting_for_resume.push(waiting);
            }
        }
        let mut changed = false;
        for RequestWaitingForResume {
            terminal_id, msg, ..
        } in ready
        {
            if self.app.resumed_agent_runs(&terminal_id) {
                changed |= self.handle_api_request_with_shutdown_check(msg);
                continue;
            }
            let response = serde_json::to_string(&api::schema::ErrorResponse {
                id: msg.request.id,
                error: api::schema::ErrorBody {
                    code: "agent_not_ready".into(),
                    message: "the agent is still resuming its session, try again".into(),
                },
            })
            .unwrap_or_else(|_| "{}".to_owned());
            let _ = msg.respond_to.send(response);
        }
        changed
    }

    pub(super) fn next_resume_poll(&self, now: Instant) -> Option<Instant> {
        (!self.requests_waiting_for_resume.is_empty()).then(|| now + RESUME_POLL_INTERVAL)
    }

    fn pane_read_or_typed_into(
        &self,
        method: &api::schema::Method,
    ) -> Option<crate::app::TerminalTarget> {
        use api::schema::Method;
        match method {
            Method::AgentRead(params) => self.app.resolve_agent_target(&params.target),
            Method::AgentPrompt(params) => self.app.resolve_agent_target(&params.target),
            Method::AgentSendKeys(params) => self.app.resolve_agent_target(&params.target),
            Method::PaneRead(params) => self.app.resolve_terminal_target(&params.pane_id),
            Method::PaneSendText(params) => self.app.resolve_terminal_target(&params.pane_id),
            Method::PaneSendKeys(params) => self.app.resolve_terminal_target(&params.pane_id),
            Method::PaneSendInput(params) => self.app.resolve_terminal_target(&params.pane_id),
            Method::PaneProcessInfo(params) => {
                self.app.resolve_terminal_target(params.pane_id.as_deref()?)
            }
            _ => return None,
        }
        .ok()
    }
}
