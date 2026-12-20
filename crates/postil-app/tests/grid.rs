use postil_app::grid::{
    COLUMNS, DEFAULT_H, DEFAULT_W, Drag, DragKind, Grid, Layout, MAX_ROWS, MIN_H, MIN_W, Metrics,
    Placement, Rect, load_layout, save_layout,
};

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

// The scenarios below need two default cards side by side on the first row.
const _: () = assert!(COLUMNS >= 2 * DEFAULT_W);

/// A default-sized card.
fn card(x: u32, y: u32) -> Rect {
    Rect {
        x,
        y,
        w: DEFAULT_W,
        h: DEFAULT_H,
    }
}

/// Where the n-th default card goes: row-major over the columns.
fn slot(n: u32) -> Rect {
    let per_row = COLUMNS / DEFAULT_W;
    card((n % per_row) * DEFAULT_W, (n / per_row) * DEFAULT_H)
}

fn metrics() -> Metrics {
    Metrics {
        col_width: 100.0,
        row_height: 80.0,
        gap: 10.0,
    }
}

fn drag(id: &str, kind: DragKind, dx: f32, dy: f32) -> Drag {
    Drag {
        id: id.to_string(),
        kind,
        dx,
        dy,
    }
}

#[test]
fn places_cards_without_overlap() {
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let grid = Grid::from_layout(&Layout::default(), &ids(&names));
    let rects: Vec<Rect> = names.iter().map(|n| grid.rect(n).unwrap()).collect();

    for (n, rect) in rects.iter().enumerate() {
        assert_eq!(*rect, slot(n as u32), "card {n} takes the first free slot");
    }
    for (i, a) in rects.iter().enumerate() {
        assert!(a.x + a.w <= COLUMNS);
        for b in &rects[i + 1..] {
            assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
        }
    }
}

/// Two default cards side by side on the first row.
fn two_cards() -> Grid {
    Grid::from_layout(&Layout::default(), &ids(&["a", "b"]))
}

#[test]
fn drag_snaps_and_rejects_collision() {
    let mut grid = two_cards();
    let m = metrics();
    let pitch_x = m.col_width + m.gap;
    let pitch_y = m.row_height + m.gap;

    // Under half a row: snaps back to the same cell.
    let stay = grid
        .apply_drag(&drag("a", DragKind::Move, 0.0, pitch_y * 0.4), &m)
        .unwrap();
    assert_eq!(stay, slot(0));

    // Just over half a row: snaps one row down.
    let down = grid
        .apply_drag(&drag("a", DragKind::Move, 0.0, pitch_y * 0.6), &m)
        .unwrap();
    assert_eq!(down, card(0, 1));

    // One column left of "b" would overlap "a": rejected, "b" stays.
    let rejected = grid.apply_drag(&drag("b", DragKind::Move, -pitch_x, 0.0), &m);
    assert!(rejected.is_err());
    assert_eq!(grid.rect("b"), Some(slot(1)));
}

#[test]
fn resize_is_clamped_and_rejects_collision() {
    let mut grid = two_cards();
    let m = metrics();
    let pitch_x = m.col_width + m.gap;

    // One more column for "a" reaches "b": rejected.
    assert!(
        grid.apply_drag(&drag("a", DragKind::Resize, pitch_x, 0.0), &m)
            .is_err()
    );
    assert_eq!(grid.rect("a").unwrap().w, DEFAULT_W);

    // Growing "b" past the right edge stops at the last column.
    let wide = grid
        .apply_drag(&drag("b", DragKind::Resize, 9000.0, 0.0), &m)
        .unwrap();
    assert_eq!(wide.x + wide.w, COLUMNS);

    // Shrinking far below the minimum stops at the minimum size.
    let small = grid
        .apply_drag(&drag("b", DragKind::Resize, -9000.0, -9000.0), &m)
        .unwrap();
    assert_eq!((small.w, small.h), (MIN_W, MIN_H));
}

#[test]
fn move_is_clamped_to_the_columns() {
    let mut grid = two_cards();

    let clamped = grid
        .apply_drag(&drag("b", DragKind::Move, 9000.0, 0.0), &metrics())
        .unwrap();

    assert_eq!(clamped.x, COLUMNS - DEFAULT_W);
}

#[test]
fn huge_drags_stay_inside_the_row_limit() {
    let mut grid = two_cards();
    let m = metrics();

    let far = grid
        .apply_drag(&drag("a", DragKind::Move, f32::MAX, f32::MAX), &m)
        .unwrap();
    assert_eq!((far.x + far.w, far.y + far.h), (COLUMNS, MAX_ROWS));

    let tall = grid
        .apply_drag(&drag("a", DragKind::Resize, f32::MAX, f32::MAX), &m)
        .unwrap();
    assert!(tall.x + tall.w <= COLUMNS && tall.y + tall.h <= MAX_ROWS);
}

#[test]
fn layout_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config").join("layout.toml");
    let mut grid = Grid::from_layout(&Layout::default(), &ids(&["a", "b"]));
    grid.commit(
        "b",
        Rect {
            x: 6,
            y: 5,
            w: 3,
            h: 2,
        },
    )
    .unwrap();

    save_layout(&path, &grid.to_layout()).unwrap();
    let loaded = load_layout(&path).unwrap().layout;

    assert_eq!(loaded, grid.to_layout());
    assert_eq!(Grid::from_layout(&loaded, &ids(&["a", "b"])), grid);
}

#[test]
fn unknown_and_colliding_entries_are_ignored() {
    let layout = Layout {
        card: vec![
            Placement::new("gone", slot(0)),
            Placement::new("a", slot(0)),
            Placement::new("b", card(1, 1)),
        ],
    };
    let grid = Grid::from_layout(&layout, &ids(&["a", "b", "new"]));

    assert_eq!(grid.rect("gone"), None);
    assert_eq!(grid.rect("a"), Some(slot(0)));
    assert_eq!(
        grid.rect("b"),
        Some(slot(1)),
        "the colliding entry is re-placed"
    );
    assert_eq!(grid.rect("new"), Some(slot(2)));
}

#[test]
fn huge_values_in_layout_toml_are_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.toml");
    let max = u32::MAX;
    std::fs::write(
        &path,
        format!(
            "[[card]]\nid = \"a\"\nx = {max}\ny = {max}\nw = {DEFAULT_W}\nh = {DEFAULT_H}\n\n\
             [[card]]\nid = \"b\"\nx = 0\ny = {max}\nw = 0\nh = 0\n\n\
             [[card]]\nid = \"d\"\nx = {max}\ny = {max}\nw = {max}\nh = {max}\n"
        ),
    )
    .unwrap();

    let layout = load_layout(&path).unwrap().layout;
    let names = ["a", "b", "c", "d"];
    let grid = Grid::from_layout(&layout, &ids(&names));

    let rects: Vec<Rect> = names.iter().map(|n| grid.rect(n).unwrap()).collect();
    for (i, r) in rects.iter().enumerate() {
        assert!(r.w >= MIN_W && r.h >= MIN_H, "{r:?}");
        assert!(r.x + r.w <= COLUMNS && r.y + r.h <= MAX_ROWS, "{r:?}");
        assert!(
            rects[i + 1..].iter().all(|other| !r.overlaps(other)),
            "{r:?}"
        );
    }
}

#[test]
fn a_full_grid_leaves_new_cards_unplaced() {
    let layout = Layout {
        card: vec![Placement {
            id: "a".into(),
            x: 0,
            y: 0,
            w: COLUMNS,
            h: MAX_ROWS,
            hidden: false,
        }],
    };

    let grid = Grid::from_layout(&layout, &ids(&["a", "b"]));

    assert_eq!(
        grid.rect("a"),
        Some(Rect {
            x: 0,
            y: 0,
            w: COLUMNS,
            h: MAX_ROWS
        })
    );
    assert_eq!(grid.rect("b"), None);
}

#[test]
fn corrupt_toml_falls_back_to_default() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.toml");
    std::fs::write(&path, "[[card]\nid = ").unwrap();

    let loaded = load_layout(&path).unwrap();

    assert_eq!(loaded.layout, Layout::default());
    assert!(!path.exists());
    let backup = dir.path().join("layout.toml.bak");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "[[card]\nid = ");
    let notice = loaded.notice.unwrap();
    assert!(notice.contains("layout.toml.bak"), "{notice}");
    assert!(notice.contains("line 1"), "{notice}");
}
