use super::*;

#[tokio::test]
async fn a_placeholder_shows_a_plus_instead_of_its_shell() {
    let mut workspace = Workspace::test_new("one");
    let left = workspace.tabs[0].root_pane;
    let right = workspace.test_split(Direction::Horizontal);
    for (pane, text) in [(left, b"LEFT"), (right, b"RGHT")] {
        workspace.insert_test_runtime(
            pane,
            crate::terminal::TerminalRuntime::test_with_screen_bytes(20, 8, text),
        );
    }
    workspace.tabs[0].layout.focus_pane(left);
    workspace.tabs[0].layout.mark_placeholder(right);
    let app = app_with(workspace);
    let surface = surface_for(&app, 0, SurfaceArea::new(SURFACE, 26));
    let view = TabSurfaceView {
        target: surface.target,
        pane_infos: &surface.pane_infos,
        split_borders: &surface.split_borders,
    };

    let mut terminal = Terminal::new(TestBackend::new(SURFACE.width, SURFACE.height)).unwrap();
    terminal
        .draw(|frame| render_tab_surface(&app, &TerminalRuntimeRegistry::new(), view, frame))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let text_in = |rect: Rect| {
        rect.positions()
            .map(|position| buffer[position].symbol())
            .collect::<String>()
    };
    let inner = |pane| {
        surface
            .pane_infos
            .iter()
            .find(|info| info.id == pane)
            .unwrap()
            .inner_rect
    };
    assert!(text_in(inner(left)).contains("LEFT"));
    let placeholder = text_in(inner(right));
    assert!(!placeholder.contains("RGHT"), "{placeholder:?}");
    assert_eq!(placeholder.trim(), "+");
}

#[test]
fn a_two_column_tab_tiles_either_side_of_the_reserved_seam() {
    let mut workspace = Workspace::test_new("one");
    workspace.test_split(Direction::Horizontal);
    let app = app_with(workspace);

    let surface = surface_for(&app, 0, SurfaceArea::new(SURFACE, 26));

    assert_eq!(surface.reserved, Some(Rect::new(40, 0, 26, 19)));
    let rects: Vec<_> = surface.pane_infos.iter().map(|info| info.rect).collect();
    assert_eq!(
        rects,
        vec![Rect::new(0, 0, 40, 19), Rect::new(66, 0, 40, 19)]
    );
    // the seam is the client's, so the root split offers no drag handle
    assert!(surface.split_borders.is_empty());
    assert_eq!(surface.pane_bounds, SURFACE);
}

#[test]
fn a_tab_without_a_seam_keeps_the_reservation_at_the_edge() {
    let edge = Some(Rect::new(0, 0, 26, 19));
    let tiled_right_of_it = |surface: &TabSurfaceLayout| {
        surface
            .pane_infos
            .iter()
            .all(|info| info.rect.x >= 26 && info.rect.right() <= 106)
    };

    let single = app_with(Workspace::test_new("single"));
    let surface = surface_for(&single, 0, SurfaceArea::new(SURFACE, 26));
    assert_eq!(surface.reserved, edge);
    assert_eq!(surface.pane_infos[0].rect, Rect::new(26, 0, 80, 19));

    let mut stacked = Workspace::test_new("stacked");
    stacked.test_split(Direction::Vertical);
    let stacked = app_with(stacked);
    let surface = surface_for(&stacked, 0, SurfaceArea::new(SURFACE, 26));
    assert_eq!(surface.reserved, edge);
    assert!(tiled_right_of_it(&surface));

    let mut zoomed = Workspace::test_new("zoomed");
    zoomed.test_split(Direction::Horizontal);
    zoomed.tabs[0].zoomed = true;
    let zoomed = app_with(zoomed);
    let surface = surface_for(&zoomed, 0, SurfaceArea::new(SURFACE, 26));
    assert_eq!(surface.reserved, edge);
    assert_eq!(surface.pane_infos[0].rect, Rect::new(26, 0, 80, 19));

    // too narrow to keep 20 columns a side once the sidebar is taken out
    let mut narrow = Workspace::test_new("narrow");
    narrow.test_split(Direction::Horizontal);
    let narrow = app_with(narrow);
    let surface = surface_for(&narrow, 0, SurfaceArea::new(Rect::new(0, 0, 60, 19), 26));
    assert_eq!(surface.reserved, Some(Rect::new(0, 0, 26, 19)));
    assert!(surface.pane_infos.iter().all(|info| info.rect.x >= 26));
}

#[test]
fn no_reservation_leaves_the_surface_whole() {
    let mut workspace = Workspace::test_new("one");
    workspace.test_split(Direction::Horizontal);
    let app = app_with(workspace);

    let surface = surface_for(&app, 0, SURFACE.into());

    assert_eq!(surface.reserved, None);
    assert_eq!(surface.pane_infos[0].rect.x, 0);
    assert_eq!(surface.split_borders.len(), 1);
}

// a background tab sized for a shape it will not show is resized the moment it is shown
#[tokio::test]
async fn background_tabs_are_sized_for_their_own_shape() {
    let mut workspace = Workspace::test_new("mixed");
    let columns_tab = 0;
    workspace.test_split(Direction::Horizontal);
    let single_tab = workspace.test_add_tab(Some("single"));
    let mut runtimes = Vec::new();
    for tab_index in [columns_tab, single_tab] {
        for pane in workspace.tabs[tab_index].layout.pane_ids() {
            workspace.tabs[tab_index].runtimes.insert(
                pane,
                crate::terminal::TerminalRuntime::test_with_screen_bytes(10, 5, b""),
            );
            runtimes.push((tab_index, pane));
        }
    }
    let app = app_with(workspace);
    let area = SurfaceArea::new(SURFACE, 26);
    for tab_index in [columns_tab, single_tab] {
        resize_tab_surface(
            &app,
            &TerminalRuntimeRegistry::new(),
            0,
            tab_index,
            area,
            crate::kitty_graphics::HostCellSize::default(),
        );
    }

    for (tab_index, pane) in runtimes {
        let resized = app.workspaces[0].tabs[tab_index].runtimes[&pane].current_size();
        let shown = surface_for(&app, tab_index, area)
            .pane_infos
            .into_iter()
            .find(|info| info.id == pane)
            .expect("pane laid out");
        // the hidden size is exactly the one the tab gets once it is the one on screen
        assert_eq!(
            resized,
            (shown.inner_rect.height, shown.inner_rect.width),
            "tab {tab_index}"
        );
    }
}
