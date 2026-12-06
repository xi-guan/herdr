use std::collections::{HashMap, HashSet, VecDeque};

mod actions;
mod agent_sidebar;
mod aggregate_navigation;
mod machine_diagnostics;
mod workspace_navigation;
use workspace_navigation::{PendingWorkspaceHighlight, WorkspaceNavigationTarget};
mod composition;
mod config;
mod context_menu;
mod copy_mode;
mod endpoint_agent_state;
mod endpoint_agents;
mod endpoint_navigation;
mod endpoint_notices;
mod endpoint_sidebar;
mod endpoints;
pub(super) use endpoints::*;
mod global_menu;
mod graphics;
mod hidden_search;
mod input;
mod input_source;
mod link_hover;
mod mobile;
mod mouse;
mod notification_policy;
mod notifications;
mod overlay_input;
mod preferences;
mod render;
mod scroll;
mod settings;
mod sidebar_tree;
mod spinner;
mod state;
mod surface_patch;
mod text_editor;
mod waiting_agents;
mod word_selection;
mod workspace_groups;
mod worktrees;
use text_editor::TextEditor;
use word_selection::ClientWordSelection;

pub(in crate::client::shell) use render::sidebar;
pub(super) use spinner::SpinnerRepaint;
pub(crate) use state::*;
#[cfg(test)]
pub(super) use surface_patch::apply_composed_surface_patch;
pub(super) use surface_patch::{ClientComposedSurfacePatch, ClientPaneSurfacePatchOutcome};

use crossterm::event::KeyCode;
#[cfg(test)]
use crossterm::event::{KeyModifiers, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use unicode_width::UnicodeWidthStr;

use super::endpoint::{ClientEndpointId, ClientEndpointStatus, SavedSshEndpoint};
use crate::app::state::Palette;
use crate::config::{
    Config, LiveKeybindConfig, SidebarCollapsedModeConfig, SpacesSidebarConfig,
    TabBarPositionConfig,
};
use crate::protocol::{
    ClientMessage, ClientMousePosition, ClientPaneInputEvent, ClientShellSnapshot, ClientShellTab,
    ClientShellWorkspace, ClientSurfaceSize, FrameData, PaneSurfaceFrame, SemanticNotification,
    SemanticNotificationKind, SemanticNotificationSound,
};
#[cfg(test)]
use crate::raw_input::RawInputEvent;

fn target_event_message(target: ClientInputTarget, event: ClientPaneInputEvent) -> ClientMessage {
    match target {
        ClientInputTarget::Pane(pane_id) => ClientMessage::ClientShellPaneInput {
            pane_id,
            events: vec![event],
        },
        ClientInputTarget::Popup(terminal_id) => ClientMessage::ClientShellPopupInput {
            terminal_id,
            events: vec![event],
        },
    }
}

fn push_target_event(
    target: ClientInputTarget,
    event: ClientPaneInputEvent,
    outcome: &mut ClientShellInput,
) {
    match target {
        ClientInputTarget::Pane(pane_id) => {
            if let Some(ClientMessage::ClientShellPaneInput {
                pane_id: pending_pane,
                events,
            }) = outcome.requests.last_mut()
            {
                if *pending_pane == pane_id {
                    events.push(event);
                    return;
                }
            }
            outcome.requests.push(target_event_message(
                ClientInputTarget::Pane(pane_id),
                event,
            ));
        }
        ClientInputTarget::Popup(terminal_id) => {
            if let Some(ClientMessage::ClientShellPopupInput {
                terminal_id: pending_terminal,
                events,
            }) = outcome.requests.last_mut()
            {
                if *pending_terminal == terminal_id {
                    events.push(event);
                    return;
                }
            }
            outcome.requests.push(target_event_message(
                ClientInputTarget::Popup(terminal_id),
                event,
            ));
        }
    }
}

fn contains(rect: Rect, point: (u16, u16)) -> bool {
    rect.width > 0
        && rect.height > 0
        && point.0 >= rect.x
        && point.0 < rect.right()
        && point.1 >= rect.y
        && point.1 < rect.bottom()
}

fn pane_surface_topology_signature(surface: &PaneSurfaceFrame) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn write(hash: &mut u64, bytes: &[u8]) {
        for byte in bytes {
            *hash ^= u64::from(*byte);
            *hash = hash.wrapping_mul(PRIME);
        }
        *hash ^= 0xff;
        *hash = hash.wrapping_mul(PRIME);
    }

    let mut pane_ids = surface
        .panes
        .iter()
        .map(|pane| pane.pane_id.as_bytes())
        .collect::<Vec<_>>();
    pane_ids.sort_unstable();
    let mut hash = OFFSET;
    for pane_id in pane_ids {
        write(&mut hash, pane_id);
    }
    let mut splits = surface.splits.iter().collect::<Vec<_>>();
    splits.sort_by(|left, right| left.path.cmp(&right.path));
    for split in splits {
        write(
            &mut hash,
            &[match split.direction {
                crate::protocol::PaneSurfaceSplitDirection::Horizontal => 0,
                crate::protocol::PaneSurfaceSplitDirection::Vertical => 1,
            }],
        );
        write(
            &mut hash,
            &split
                .path
                .iter()
                .map(|right| u8::from(*right))
                .collect::<Vec<_>>(),
        );
    }
    hash
}

fn status_icon(
    status: crate::api::schema::AgentStatus,
    style: crate::config::StatusIndicatorStyle,
) -> &'static str {
    use crate::api::schema::AgentStatus;
    use crate::config::StatusIndicatorStyle;
    match (style, status) {
        (
            StatusIndicatorStyle::Dots,
            AgentStatus::Working | AgentStatus::Blocked | AgentStatus::Done,
        ) => "●",
        (StatusIndicatorStyle::Dots, AgentStatus::Idle) => "○",
        (StatusIndicatorStyle::Dots, AgentStatus::Unknown) => "·",
        (StatusIndicatorStyle::Symbols, AgentStatus::Blocked) => "×",
        (StatusIndicatorStyle::Symbols, AgentStatus::Working) => "◐",
        (StatusIndicatorStyle::Symbols, AgentStatus::Done) => "✓",
        (StatusIndicatorStyle::Symbols, AgentStatus::Idle) => "○",
        (StatusIndicatorStyle::Symbols, AgentStatus::Unknown) => "·",
    }
}

/// space rows and the collapsed list: dots say only whether something wants you.
fn space_status_glyph(
    status: crate::api::schema::AgentStatus,
    style: crate::config::StatusIndicatorStyle,
) -> &'static str {
    use crate::api::schema::AgentStatus;
    use crate::config::StatusIndicatorStyle;
    match (style, status) {
        // a middle dot vanishes beside digits; a dash reads as "no agent here"
        (StatusIndicatorStyle::Dots, AgentStatus::Unknown) => "–",
        _ => status_icon(status, style),
    }
}

/// the one-cell agent mark of the agents view and the collapsed list, turning while it works.
fn agent_status_glyph(
    status: crate::api::schema::AgentStatus,
    style: crate::config::StatusIndicatorStyle,
    frame: u64,
) -> &'static str {
    if status_turns(status, style) {
        spinner::single_cell(frame)
    } else {
        space_status_glyph(status, style)
    }
}

/// only the dots style animates, and only a working agent; the symbols are static by design.
fn status_turns(
    status: crate::api::schema::AgentStatus,
    style: crate::config::StatusIndicatorStyle,
) -> bool {
    style == crate::config::StatusIndicatorStyle::Dots
        && status == crate::api::schema::AgentStatus::Working
}

/// one cell of an agent row's bar in the spaces tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarCell {
    Static(&'static str),
    Turning(spinner::SpinnerGlyph),
}

impl BarCell {
    fn symbol(self, frame: u64) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Static(symbol) => symbol.into(),
            Self::Turning(glyph) => glyph.symbol(frame).into(),
        }
    }
}

/// the column an agent row's bar owns on each of its first two rows; a lone row turns one cell.
fn agent_bar_cells(
    status: crate::api::schema::AgentStatus,
    style: crate::config::StatusIndicatorStyle,
    rows: usize,
) -> [BarCell; 2] {
    use crate::api::schema::AgentStatus;
    use crate::config::StatusIndicatorStyle;
    use spinner::SpinnerGlyph;
    match (style, status) {
        (StatusIndicatorStyle::Dots, AgentStatus::Working) if rows > 1 => [
            BarCell::Turning(SpinnerGlyph::RingTop),
            BarCell::Turning(SpinnerGlyph::RingBottom),
        ],
        (StatusIndicatorStyle::Dots, AgentStatus::Working) => {
            [BarCell::Turning(SpinnerGlyph::Single); 2]
        }
        // idle keeps the line and drops its weight
        (StatusIndicatorStyle::Dots, AgentStatus::Idle) => [BarCell::Static("│"); 2],
        // box-drawing verticals join across rows into one unbroken line
        (StatusIndicatorStyle::Dots, _) => [BarCell::Static("┃"); 2],
        (StatusIndicatorStyle::Symbols, status) => [
            BarCell::Static(status_icon(status, StatusIndicatorStyle::Symbols)),
            BarCell::Static(" "),
        ],
    }
}

/// the colour of a state written out as text, apart from the mark's own table.
fn status_text_color(
    status: crate::api::schema::AgentStatus,
    palette: &Palette,
) -> ratatui::style::Color {
    use crate::api::schema::AgentStatus;
    match status {
        AgentStatus::Blocked => palette.red,
        AgentStatus::Working => palette.yellow,
        AgentStatus::Done => palette.teal,
        AgentStatus::Idle => palette.green,
        AgentStatus::Unknown => palette.overlay0,
    }
}

fn status_dot(status: crate::api::schema::AgentStatus) -> &'static str {
    status_icon(status, crate::config::StatusIndicatorStyle::Dots)
}

fn status_priority(status: crate::api::schema::AgentStatus) -> u8 {
    use crate::api::schema::AgentStatus;
    match status {
        AgentStatus::Blocked => 4,
        AgentStatus::Done => 3,
        AgentStatus::Working => 2,
        AgentStatus::Idle => 1,
        AgentStatus::Unknown => 0,
    }
}

fn status_text(status: crate::api::schema::AgentStatus) -> &'static str {
    use crate::api::schema::AgentStatus;
    match status {
        AgentStatus::Working => "working",
        AgentStatus::Blocked => "blocked",
        AgentStatus::Done => "done",
        AgentStatus::Idle => "idle",
        AgentStatus::Unknown => "unknown",
    }
}

fn status_color(
    status: crate::api::schema::AgentStatus,
    palette: &Palette,
) -> ratatui::style::Color {
    use crate::api::schema::AgentStatus;
    crate::color::attention_color(status, palette).unwrap_or_else(|| match status {
        AgentStatus::Unknown => palette.overlay0,
        _ => settled_status_color(palette),
    })
}

/// the dimmest grey that still reads on the dim wash, then on the active row's fill.
fn settled_status_color(palette: &Palette) -> ratatui::style::Color {
    const FLOOR: f32 = 1.6;
    let row = palette.active_row_bg;
    let settled = crate::color::lift_until_legible(
        palette.surface1,
        palette.overlay0,
        palette.surface_dim,
        FLOOR,
    );
    // some themes pitch overlay0 against the row itself, so the walk continues toward text
    match crate::color::contrast_ratio(settled, row) {
        Some(ratio) if ratio < FLOOR => {
            crate::color::lift_until_legible(settled, palette.text, row, FLOOR)
        }
        _ => settled,
    }
}

/// `hole` keeps chrome already drawn where the endpoint left the surface's columns free.
fn blit_pane_surface(target: &mut FrameData, source: &FrameData, area: Rect, hole: Rect) {
    let copy_width = source.width.min(area.width);
    let copy_height = source.height.min(area.height);
    let hyperlink_base = target.hyperlinks.len() as u32;
    target.hyperlinks.extend(source.hyperlinks.iter().cloned());

    for row in 0..copy_height {
        for col in 0..copy_width {
            let source_index = row as usize * source.width as usize + col as usize;
            let target_x = area.x + col;
            let target_y = area.y + row;
            if contains(hole, (target_x, target_y)) {
                continue;
            }
            let target_index = target_y as usize * target.width as usize + target_x as usize;
            let (Some(source_cell), Some(target_cell)) = (
                source.cells.get(source_index),
                target.cells.get_mut(target_index),
            ) else {
                continue;
            };
            *target_cell = source_cell.clone();
            target_cell.hyperlink = source_cell.hyperlink.and_then(|index| {
                ((index as usize) < source.hyperlinks.len()).then_some(hyperlink_base + index)
            });
        }
    }

    target.cursor = source.cursor.as_ref().and_then(|cursor| {
        (cursor.x < copy_width && cursor.y < copy_height).then(|| crate::protocol::CursorState {
            x: area.x + cursor.x,
            y: area.y + cursor.y,
            visible: cursor.visible,
            shape: cursor.shape,
        })
    });
    target.graphics.clear();
}

#[cfg(test)]
mod tests;
