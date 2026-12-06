use ratatui::style::{Color, Style};
use ratatui::text::Span;
use std::path::{Path, PathBuf};

pub(crate) const OTHER_GROUP: &str = "other";
pub(super) const ALL_GROUP: &str = "all";
const ALL_MARK: &str = "\u{f009}";
const BOARD_GROUP: &str = "board";
const BOARD_ICON: &str = "tasks";

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct WorkspaceGroup {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) icon: Option<String>,
    #[serde(default)]
    folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkspaceGroups(Vec<WorkspaceGroup>);

impl WorkspaceGroups {
    pub(crate) fn load(path: &Path, home: &Path) -> std::io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(Self::parse(&bytes, home)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn parse(json: &[u8], home: &Path) -> serde_json::Result<Self> {
        let mut groups: Vec<WorkspaceGroup> = serde_json::from_slice(json)?;
        for group in &mut groups {
            for folder in &mut group.folders {
                if let Ok(rest) = folder.strip_prefix("~") {
                    *folder = home.join(rest);
                }
            }
        }
        Ok(Self(groups))
    }

    pub(crate) fn from_workbench_config() -> Self {
        let Ok(home) = crate::integration::env::home_dir() else {
            return Self::default();
        };
        let path = home.join(".config/workbench/spaces.json");
        Self::load(&path, &home).unwrap_or_else(|err| {
            tracing::warn!(path = %path.display(), %err, "ignoring unreadable workspace groups");
            Self::default()
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &WorkspaceGroup> {
        self.0.iter()
    }

    pub(crate) fn group_of(&self, cwd: Option<&str>) -> &str {
        let Some(cwd) = cwd.map(Path::new) else {
            return OTHER_GROUP;
        };
        self.0
            .iter()
            .flat_map(|group| group.folders.iter().map(move |folder| (group, folder)))
            .filter(|(_, folder)| cwd.starts_with(folder))
            .max_by_key(|(_, folder)| folder.components().count())
            .map_or(OTHER_GROUP, |(group, _)| group.name.as_str())
    }
}

pub(super) fn classify(
    groups: &WorkspaceGroups,
    snapshot: &crate::protocol::ClientShellSnapshot,
) -> Vec<String> {
    let parents = snapshot
        .workspaces
        .iter()
        .filter_map(|workspace| {
            workspace
                .worktree
                .as_ref()
                .filter(|worktree| !worktree.is_linked_worktree)
                .map(|worktree| (worktree.key.as_str(), workspace.identity_cwd.as_deref()))
        })
        .collect::<std::collections::HashMap<_, _>>();
    snapshot
        .workspaces
        .iter()
        .map(|workspace| {
            if workspace.tokens.iter().any(|(key, _)| key == BOARD_GROUP) {
                return BOARD_GROUP.to_owned();
            }
            let cwd = workspace
                .worktree
                .as_ref()
                .filter(|worktree| worktree.is_linked_worktree)
                .and_then(|worktree| parents.get(worktree.key.as_str()).copied())
                .unwrap_or(workspace.identity_cwd.as_deref());
            groups.group_of(cwd).to_owned()
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct GroupFilter<'a> {
    groups: &'a WorkspaceGroups,
    members: &'a [String],
    selected: Option<&'a str>,
}

impl<'a> GroupFilter<'a> {
    pub(super) fn new(
        groups: &'a WorkspaceGroups,
        members: &'a [String],
        selected: Option<&'a str>,
        active: bool,
    ) -> Option<Self> {
        (active && !groups.is_empty()).then_some(Self {
            groups,
            members,
            selected,
        })
    }

    pub(super) fn groups(&self) -> &'a WorkspaceGroups {
        self.groups
    }

    pub(super) fn selected(&self) -> Option<&'a str> {
        self.selected
    }

    pub(super) fn group_of_workspace(&self, index: usize) -> &'a str {
        self.members.get(index).map_or(OTHER_GROUP, String::as_str)
    }

    pub(super) fn shows_workspace(&self, index: usize) -> bool {
        self.selected
            .is_none_or(|selected| self.group_of_workspace(index) == selected)
    }

    pub(super) fn shows(&self, cwd: Option<&str>) -> bool {
        self.selected
            .is_none_or(|selected| self.groups.group_of(cwd) == selected)
    }
}

pub(super) fn retain_group(
    entries: &mut Vec<super::WorkspaceEntry>,
    filter: Option<GroupFilter<'_>>,
) {
    if let Some(filter) = filter {
        entries.retain(|entry| filter.shows_workspace(entry.index));
    }
}

pub(super) struct BarGroup<'a> {
    pub(super) key: Option<&'a str>,
    pub(super) name: &'a str,
    pub(super) mark: String,
    pub(super) populated: bool,
}

pub(super) fn group_color(
    groups: &WorkspaceGroups,
    name: &str,
    palette: &crate::app::state::Palette,
) -> Color {
    let colors = [
        palette.blue,
        palette.green,
        palette.teal,
        palette.mauve,
        palette.peach,
        palette.yellow,
    ];
    groups
        .iter()
        .position(|group| group.name == name)
        .map_or(palette.overlay0, |at| colors[at % colors.len()])
}

pub(super) fn badge_width(groups: &WorkspaceGroups) -> u16 {
    groups
        .iter()
        .map(|group| group_mark(group.icon.as_deref(), &group.name))
        .chain([
            group_mark(None, OTHER_GROUP),
            group_mark(Some(BOARD_ICON), BOARD_GROUP),
        ])
        .map(|mark| super::render::display_width(&mark))
        .max()
        .unwrap_or(1)
        .saturating_add(1)
}

pub(super) fn group_badge(
    groups: &WorkspaceGroups,
    name: &str,
    palette: &crate::app::state::Palette,
) -> Vec<Span<'static>> {
    let icon = groups
        .iter()
        .find(|group| group.name == name)
        .map_or((name == BOARD_GROUP).then_some(BOARD_ICON), |group| {
            group.icon.as_deref()
        });
    vec![
        Span::styled(
            group_mark(icon, name),
            Style::default().fg(group_color(groups, name, palette)),
        ),
        Span::raw(" "),
    ]
}

pub(super) fn bar_groups<'a>(
    filter: GroupFilter<'a>,
    snapshot: &crate::protocol::ClientShellSnapshot,
) -> Vec<BarGroup<'a>> {
    let groups = filter.groups;
    let held = filter
        .members
        .iter()
        .map(String::as_str)
        .chain(
            snapshot
                .hidden_workspaces
                .iter()
                .map(|hidden| groups.group_of(Some(hidden.cwd.as_str()))),
        )
        .collect::<std::collections::HashSet<_>>();
    let mut bar = groups
        .iter()
        .map(|group| BarGroup {
            key: Some(&group.name),
            name: &group.name,
            mark: group_mark(group.icon.as_deref(), &group.name),
            populated: held.contains(group.name.as_str()),
        })
        .collect::<Vec<_>>();
    if held.contains(BOARD_GROUP) && groups.iter().all(|group| group.name != BOARD_GROUP) {
        bar.push(BarGroup {
            key: Some(BOARD_GROUP),
            name: BOARD_GROUP,
            mark: group_mark(Some(BOARD_ICON), BOARD_GROUP),
            populated: true,
        });
    }
    if held.contains(OTHER_GROUP) && groups.iter().all(|group| group.name != OTHER_GROUP) {
        bar.push(BarGroup {
            key: Some(OTHER_GROUP),
            name: OTHER_GROUP,
            mark: group_mark(None, OTHER_GROUP),
            populated: true,
        });
    }
    bar.push(BarGroup {
        key: None,
        name: ALL_GROUP,
        mark: ALL_MARK.to_owned(),
        populated: true,
    });
    bar
}

impl super::ClientShellState {
    pub(super) fn workspace_groups_active(&self) -> bool {
        self.endpoints.len() == 1 && !self.mobile_layout_active()
    }

    pub(super) fn workspace_group_filter(&self) -> Option<GroupFilter<'_>> {
        GroupFilter::new(
            &self.config.workspace_groups,
            &self.workspace_group_members,
            self.workspace_group.as_deref(),
            self.workspace_groups_active(),
        )
    }

    pub(super) fn group_agent_pane_ids(
        &self,
        snapshot: &crate::protocol::ClientShellSnapshot,
    ) -> Vec<String> {
        let mut agents =
            super::agent_sidebar::ordered_agent_pane_ids(snapshot, self.config.agent_panel_sort);
        if let Some(filter) = self.workspace_group_filter() {
            agents.retain(|pane_id| {
                snapshot
                    .agents
                    .iter()
                    .find(|agent| agent.pane_id == *pane_id)
                    .and_then(|agent| {
                        snapshot
                            .workspaces
                            .iter()
                            .position(|workspace| workspace.workspace_id == agent.workspace_id)
                    })
                    .is_none_or(|index| filter.shows_workspace(index))
            });
        }
        agents
    }

    pub(super) fn refresh_workspace_groups(&mut self) {
        let Some(snapshot) = self.snapshot.as_deref() else {
            return;
        };
        if self.config.workspace_groups.is_empty() {
            return;
        }
        self.workspace_group_members = classify(&self.config.workspace_groups, snapshot);
        let Some((index, focused)) = snapshot
            .workspaces
            .iter()
            .enumerate()
            .find(|(_, workspace)| workspace.focused)
        else {
            return;
        };
        let group = self.workspace_group_members[index].clone();
        let workspace_id = focused.workspace_id.clone();
        self.workspace_group_last
            .insert(group.clone(), workspace_id.clone());
        let seen = (workspace_id, group.clone());
        if self.workspace_group_focus.as_ref() != Some(&seen) {
            self.workspace_group_focus = Some(seen);
            if self
                .workspace_group
                .as_ref()
                .is_some_and(|shown| *shown != group)
            {
                self.workspace_group = Some(group);
            }
        }
    }

    /// the server hands focus to the next space in the whole list, which may sit in another group
    pub(super) fn keep_focus_in_group(
        &mut self,
        workspace_id: &str,
        close_group: bool,
        outcome: &mut super::ClientShellInput,
    ) {
        if self.workspace_group.is_none() {
            return;
        }
        let Some(snapshot) = self.snapshot.as_deref() else {
            return;
        };
        let worktree_key = snapshot
            .workspaces
            .iter()
            .find(|workspace| workspace.workspace_id == workspace_id)
            .and_then(|workspace| workspace.worktree.as_ref())
            .filter(|_| close_group)
            .map(|worktree| worktree.key.as_str());
        let closing = |index: usize| {
            let workspace = &snapshot.workspaces[index];
            workspace.workspace_id == workspace_id
                || workspace
                    .worktree
                    .as_ref()
                    .is_some_and(|worktree| Some(worktree.key.as_str()) == worktree_key)
        };
        if !snapshot
            .workspaces
            .iter()
            .position(|workspace| workspace.focused)
            .is_some_and(closing)
        {
            return;
        }
        let entries = self.navigation_workspace_entries(snapshot);
        let at = entries
            .iter()
            .position(|entry| closing(entry.index))
            .unwrap_or(0);
        let Some(target) = entries[at..]
            .iter()
            .chain(entries[..at].iter().rev())
            .find(|entry| !closing(entry.index))
            .map(|entry| snapshot.workspaces[entry.index].workspace_id.clone())
        else {
            return;
        };
        self.push_endpoint_method(
            crate::api::schema::Method::WorkspaceFocus(crate::api::schema::WorkspaceTarget {
                workspace_id: target,
            }),
            outcome,
        );
    }

    pub(super) fn select_workspace_group(
        &mut self,
        group: Option<&str>,
        outcome: &mut super::ClientShellInput,
    ) {
        outcome.repaint = true;
        if self.workspace_group.as_deref() == group {
            return;
        }
        self.workspace_group = group.map(str::to_owned);
        self.persist_chrome_preferences(outcome);
        self.workspace_scroll = 0;
        self.agent_scroll = 0;
        self.selected_hidden_workspace = None;
        let Some(name) = group else {
            if let Some((focused, _)) = self.workspace_group_focus.clone() {
                self.reveal_workspace(&focused);
            }
            return;
        };
        let Some(snapshot) = self.snapshot.as_deref() else {
            return;
        };
        let entries = self.navigation_workspace_entries(snapshot);
        let remembered = self
            .workspace_group_last
            .get(name)
            .filter(|id| {
                entries
                    .iter()
                    .any(|entry| &snapshot.workspaces[entry.index].workspace_id == *id)
            })
            .cloned();
        let Some(workspace_id) = remembered.or_else(|| {
            entries
                .first()
                .map(|entry| snapshot.workspaces[entry.index].workspace_id.clone())
        }) else {
            return;
        };
        self.reveal_workspace(&workspace_id);
        self.push_endpoint_method(
            crate::api::schema::Method::WorkspaceFocus(crate::api::schema::WorkspaceTarget {
                workspace_id,
            }),
            outcome,
        );
    }
}

pub(crate) fn group_mark(icon: Option<&str>, name: &str) -> String {
    match icon {
        Some("briefcase") => "\u{f0b1}".to_owned(),
        Some("server") => "\u{f233}".to_owned(),
        Some("flask") => "\u{f0c3}".to_owned(),
        Some("home") => "\u{f015}".to_owned(),
        Some("star") => "\u{f005}".to_owned(),
        Some("tasks") => "\u{f0ae}".to_owned(),
        _ => name
            .chars()
            .next()
            .map(|first| circled(first).unwrap_or(first))
            .map(String::from)
            .unwrap_or_default(),
    }
}

fn circled(letter: char) -> Option<char> {
    let lower = letter.to_ascii_lowercase();
    lower
        .is_ascii_lowercase()
        .then(|| 0xf0bec + 3 * (u32::from(lower) - u32::from('a')))
        .and_then(char::from_u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_path(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "herdr-workspace-groups-{name}-{}-{stamp}.json",
            std::process::id()
        ))
    }

    fn groups(json: &str) -> std::io::Result<WorkspaceGroups> {
        let path = unique_temp_path("spaces");
        std::fs::write(&path, json).unwrap();
        let groups = WorkspaceGroups::load(&path, Path::new("/Users/x"));
        let _ = std::fs::remove_file(&path);
        groups
    }

    #[test]
    fn a_folder_belongs_to_the_group_that_holds_it_most_closely() {
        let groups = groups(
            r#"[{"name": "work", "icon": "briefcase", "folders": ["~/volvo"]},
                {"name": "homelab", "folders": ["~/coaster/infra", "~/volvo/lab"]},
                {"name": "research"}]"#,
        )
        .unwrap();

        assert_eq!(
            groups.group_of(Some("/Users/x/volvo/dcsp-readonly")),
            "work"
        );
        assert_eq!(groups.group_of(Some("/Users/x/volvo")), "work");
        assert_eq!(groups.group_of(Some("/Users/x/volvo/lab/k3s")), "homelab");
        assert_eq!(
            groups.group_of(Some("/Users/x/coaster/infra/trowel")),
            "homelab"
        );
        assert_eq!(groups.group_of(Some("/Users/x/volvo-old/a")), OTHER_GROUP);
        assert_eq!(groups.group_of(Some("/Users/x/coaster/ai")), OTHER_GROUP);
        assert_eq!(groups.group_of(None), OTHER_GROUP);
        assert_eq!(
            groups
                .iter()
                .map(|group| group.name.as_str())
                .collect::<Vec<_>>(),
            ["work", "homelab", "research"]
        );
    }

    #[test]
    fn a_group_holding_home_takes_every_folder_no_other_group_holds() {
        let groups = groups(
            r#"[{"name": "work", "folders": ["~/volvo"]},
                {"name": "homelab", "folders": ["~"]}]"#,
        )
        .unwrap();

        assert_eq!(groups.group_of(Some("/Users/x/volvo/vce")), "work");
        assert_eq!(groups.group_of(Some("/Users/x/coaster/ai")), "homelab");
        assert_eq!(groups.group_of(Some("/Users/x")), "homelab");
        assert_eq!(groups.group_of(Some("/tmp/scratch")), OTHER_GROUP);
    }

    #[test]
    fn no_file_is_no_groups_and_a_broken_one_is_an_error() {
        let none =
            WorkspaceGroups::load(&unique_temp_path("missing"), Path::new("/Users/x")).unwrap();

        assert!(none.is_empty());
        assert_eq!(none.group_of(Some("/Users/x/volvo")), OTHER_GROUP);
        assert!(groups("{").is_err());
    }

    #[test]
    fn a_group_without_a_known_icon_is_marked_by_its_first_letter_in_a_circle() {
        assert_eq!(group_mark(Some("briefcase"), "work"), "\u{f0b1}");
        assert_eq!(group_mark(None, "apps"), "\u{f0bec}");
        assert_eq!(group_mark(None, "fore"), "\u{f0bfb}");
        assert_eq!(group_mark(Some("rocket"), "med"), "\u{f0c10}");
        assert_eq!(group_mark(None, OTHER_GROUP), "\u{f0c16}");
        assert_eq!(group_mark(None, "Zoo"), "\u{f0c37}");
        assert_eq!(group_mark(None, "工作"), "工");
        assert_eq!(group_mark(None, "1st"), "1");
    }
}
