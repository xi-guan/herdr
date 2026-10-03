use super::*;

#[test]
fn gutter_sits_on_the_seam_the_root_ratio_already_chose() {
    let layout = two_column_layout(0.5);
    let area = Rect::new(0, 0, 106, 20);

    let (left, gutter, right) = layout.gutter_areas(area, 26).unwrap();

    assert_eq!(left, Rect::new(0, 0, 40, 20));
    assert_eq!(gutter, Rect::new(40, 0, 26, 20));
    assert_eq!(right, Rect::new(66, 0, 40, 20));
    // no column is spent twice and none is lost
    assert_eq!(left.width + gutter.width + right.width, area.width);
}

#[test]
fn gutter_moves_with_the_root_ratio() {
    let area = Rect::new(0, 0, 106, 20);

    let (_, narrow, _) = two_column_layout(0.35).gutter_areas(area, 26).unwrap();
    let (_, wide, _) = two_column_layout(0.65).gutter_areas(area, 26).unwrap();

    assert_eq!(narrow.x, 28);
    assert_eq!(wide.x, 52);
}

#[test]
fn no_gutter_without_a_left_right_seam_to_sit_on() {
    let area = Rect::new(0, 0, 106, 20);
    let (single, _) = TileLayout::new();
    assert_eq!(single.gutter_areas(area, 26), None);

    let stacked = TileLayout::from_saved(
        Node::Split {
            direction: Direction::Vertical,
            ratio: 0.5,
            first: Box::new(Node::Pane(pane(1))),
            second: Box::new(Node::Pane(pane(2))),
        },
        pane(1),
    );
    assert_eq!(stacked.gutter_areas(area, 26), None);
}

#[test]
fn no_gutter_when_it_would_starve_a_side() {
    let layout = two_column_layout(0.5);
    // 60 wide leaves 17 a side once 26 columns are taken out
    assert_eq!(layout.gutter_areas(Rect::new(0, 0, 60, 20), 26), None);
    assert_eq!(layout.gutter_areas(Rect::new(0, 0, 20, 20), 26), None);
    // lopsided enough and the thin side starves even on a wide screen
    assert_eq!(
        two_column_layout(0.9).gutter_areas(Rect::new(0, 0, 106, 20), 26),
        None
    );
}

#[test]
fn panes_tile_either_side_of_the_gutter_without_entering_it() {
    let layout = sample_layout();
    let area = Rect::new(0, 0, 200, 20);
    let (left, gutter, right) = layout.gutter_areas(area, 26).unwrap();

    let panes = layout.panes_in(PaneArea::Gutter { left, right });

    assert_eq!(panes.len(), 4);
    for info in &panes {
        let ends_before = info.rect.x + info.rect.width <= gutter.x;
        let starts_after = info.rect.x >= gutter.x + gutter.width;
        assert!(
            ends_before || starts_after,
            "pane {:?} overlaps the gutter {gutter:?}",
            info.rect
        );
    }
    // the subtree that owned the seam still owns everything right of it
    assert_eq!(panes[0].rect, left);
}

#[test]
fn the_root_boundary_is_not_a_draggable_split_under_a_gutter() {
    let layout = sample_layout();
    let area = Rect::new(0, 0, 200, 20);
    let (left, _, right) = layout.gutter_areas(area, 26).unwrap();

    let borders = layout.splits_in(PaneArea::Gutter { left, right });

    assert_eq!(layout.splits(area).len(), 3);
    assert_eq!(borders.len(), 2);
    assert!(borders.iter().all(|border| !border.path.is_empty()));
}

// a split that creates the root seam has to size its new pane for the gutter it opens
#[test]
fn splitting_a_lone_pane_sizes_both_halves_around_the_gutter_it_opens() {
    let (layout, root) = TileLayout::new();
    let area = Rect::new(0, 0, 106, 20);

    let (left, gutter, right) = layout
        .gutter_areas_after_split(area, 26, root, Direction::Horizontal, 0.5)
        .unwrap();
    let (panes, index) = layout
        .panes_after_split_in(
            PaneArea::Gutter { left, right },
            root,
            Direction::Horizontal,
            0.5,
        )
        .unwrap();

    assert_eq!(gutter, Rect::new(40, 0, 26, 20));
    assert_eq!(index, 1);
    assert_eq!(panes[0].rect, Rect::new(0, 0, 40, 20));
    assert_eq!(panes[1].rect, Rect::new(66, 0, 40, 20));
    // a stacked split opens no seam
    assert_eq!(
        layout.gutter_areas_after_split(area, 26, root, Direction::Vertical, 0.5),
        None
    );
}

#[test]
fn a_placeholder_lasts_until_its_pane_takes_focus() {
    let mut layout = two_column_layout(0.5);
    layout.mark_placeholder(pane(2));

    layout.focus_pane(pane(1));
    assert_eq!(layout.placeholder(), Some(pane(2)));

    layout.focus_pane(pane(2));
    assert_eq!(layout.placeholder(), None);
}

#[test]
fn closing_the_pane_beside_a_placeholder_hands_it_focus_and_reveals_it() {
    let mut layout = two_column_layout(0.5);
    layout.mark_placeholder(pane(2));

    layout.close_pane(pane(1));

    assert_eq!(layout.focused(), pane(2));
    assert_eq!(layout.placeholder(), None);
}

#[test]
fn closing_a_placeholder_forgets_it() {
    let mut layout = two_column_layout(0.5);
    layout.mark_placeholder(pane(2));

    layout.close_pane(pane(2));

    assert_eq!(layout.placeholder(), None);
}
