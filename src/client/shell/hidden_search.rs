use super::preferences::SidebarView;
use super::render::put_text;
use super::*;

/// a hidden space the search keeps: its name or its directory holds the query, ignoring case.
pub(super) fn hidden_matches(
    hidden: &crate::protocol::ClientShellHiddenWorkspace,
    query: &str,
) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || hidden.label.to_lowercase().contains(&query)
        || hidden.cwd.to_lowercase().contains(&query)
}

/// the row under the view tabs: a prompt while it waits, the query and a cursor while it holds the keys.
pub(super) fn render_hidden_search(
    buffer: &mut Buffer,
    row: Rect,
    query: &TextEditor,
    focused: bool,
    palette: &Palette,
    hits: &mut ShellHitMap,
) {
    hits.hidden_search = row;
    let prompt = if focused || !query.is_empty() {
        " / "
    } else {
        " / search hidden"
    };
    put_text(
        buffer,
        row.x,
        row.y,
        row.width,
        prompt,
        Style::default().fg(palette.overlay0),
    );
    let field = Rect::new(row.x + 3, row.y, row.width.saturating_sub(3), 1);
    let style = Style::default().fg(if focused {
        palette.text
    } else {
        palette.overlay0
    });
    if focused {
        hits.hidden_search_cursor = text_editor::render(buffer, field, query, style);
    } else if !query.is_empty() {
        put_text(buffer, field.x, field.y, field.width, query, style);
    }
}

impl ClientShellState {
    /// the focused search takes the keys it can use; any other key leaves it and goes on as usual.
    pub(super) fn route_hidden_search_key(
        &mut self,
        key: &crate::input::TerminalKey,
        outcome: &mut ClientShellInput,
    ) -> bool {
        if !self.hidden_search_focused {
            return false;
        }
        // a search the last frame did not draw cannot be what the keys are aimed at
        if self.sidebar_view != SidebarView::Hidden
            || self.sidebar_collapsed
            || self.hits.hidden_search.is_empty()
        {
            self.hidden_search_focused = false;
            return false;
        }
        let (code, modifiers) = crate::config::normalize_key_combo((key.code, key.modifiers));
        match code {
            KeyCode::Esc => {
                self.hidden_query.clear();
                self.hidden_search_focused = false;
            }
            KeyCode::Enter => {
                if let Some(workspace_id) = self.hidden_search_target() {
                    self.hidden_query.clear();
                    self.hidden_search_focused = false;
                    self.restore_hidden_workspace(workspace_id, outcome);
                }
            }
            KeyCode::Up | KeyCode::Down if modifiers.is_empty() => {
                self.move_hidden_pick(code == KeyCode::Down);
            }
            _ => match self.hidden_query.handle_key(key) {
                Some(true) => self.selected_hidden_workspace = None,
                Some(false) => {}
                None => {
                    self.hidden_search_focused = false;
                    return false;
                }
            },
        }
        outcome.repaint = true;
        true
    }

    /// the picked row while the search still lists it, else the first row it lists.
    fn hidden_search_target(&self) -> Option<String> {
        let listed = &self.hits.hidden_workspaces;
        self.selected_hidden_workspace
            .as_ref()
            .filter(|picked| listed.iter().any(|(_, id)| id == *picked))
            .or_else(|| listed.first().map(|(_, id)| id))
            .cloned()
    }

    fn move_hidden_pick(&mut self, down: bool) {
        let listed = &self.hits.hidden_workspaces;
        let Some(last) = listed.len().checked_sub(1) else {
            return;
        };
        let current = self
            .selected_hidden_workspace
            .as_ref()
            .and_then(|picked| listed.iter().position(|(_, id)| id == picked));
        let next = match (current, down) {
            (None, true) => 0,
            (None, false) => last,
            (Some(index), true) => (index + 1).min(last),
            (Some(index), false) => index.saturating_sub(1),
        };
        self.selected_hidden_workspace = Some(listed[next].1.clone());
    }
}
