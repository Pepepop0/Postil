use postil_app::grid::{
    COLUMNS, Drag, DragKind, Grid, Layout, Metrics, Placement, Rect, load_layout, save_layout,
};

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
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

    assert_eq!(
        rects[0],
        Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        }
    );
    assert_eq!(
        rects[1],
        Rect {
            x: 4,
            y: 0,
            w: 4,
            h: 3
        }
    );
    assert_eq!(
        rects[2],
        Rect {
            x: 8,
            y: 0,
            w: 4,
            h: 3
        }
    );
    assert_eq!(
        rects[3],
        Rect {
            x: 0,
            y: 3,
            w: 4,
            h: 3
        }
    );
    for (i, a) in rects.iter().enumerate() {
        assert!(a.x + a.w <= COLUMNS);
        for b in &rects[i + 1..] {
            assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn drag_snaps_and_rejects_collision() {
    let mut grid = Grid::from_layout(&Layout::default(), &ids(&["a", "b", "c"]));
    let m = metrics();

    // 40px is under half a row (45px): snaps back to the same cell.
    let stay = grid
        .apply_drag(&drag("a", DragKind::Move, 0.0, 40.0), &m)
        .unwrap();
    assert_eq!(
        stay,
        Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        }
    );

    // 100px is just over half a row: snaps one row down.
    let down = grid
        .apply_drag(&drag("a", DragKind::Move, 0.0, 100.0), &m)
        .unwrap();
    assert_eq!(
        down,
        Rect {
            x: 0,
            y: 1,
            w: 4,
            h: 3
        }
    );

    // One column left of "b" would overlap "a": rejected, "b" stays.
    let rejected = grid.apply_drag(&drag("b", DragKind::Move, -100.0, 0.0), &m);
    assert!(rejected.is_err());
    assert_eq!(
        grid.rect("b"),
        Some(Rect {
            x: 4,
            y: 0,
            w: 4,
            h: 3
        })
    );

    // Moving far right is clamped to the last column, which is where "c" already is.
    let clamped = grid
        .apply_drag(&drag("c", DragKind::Move, 9000.0, 0.0), &m)
        .unwrap();
    assert_eq!(clamped.x, 8);

    // Growing "b" by two columns reaches "c": rejected.
    assert!(
        grid.apply_drag(&drag("b", DragKind::Resize, 230.0, 0.0), &m)
            .is_err()
    );
    assert_eq!(grid.rect("b").unwrap().w, 4);

    // Shrinking far below the minimum stops at 2x2.
    let small = grid
        .apply_drag(&drag("b", DragKind::Resize, -900.0, -900.0), &m)
        .unwrap();
    assert_eq!((small.w, small.h), (2, 2));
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
    let loaded = load_layout(&path).unwrap();

    assert_eq!(loaded, grid.to_layout());
    assert_eq!(Grid::from_layout(&loaded, &ids(&["a", "b"])), grid);
}

#[test]
fn unknown_and_colliding_entries_are_ignored() {
    let layout = Layout {
        card: vec![
            Placement {
                id: "gone".into(),
                x: 0,
                y: 0,
                w: 4,
                h: 3,
            },
            Placement {
                id: "a".into(),
                x: 0,
                y: 0,
                w: 4,
                h: 3,
            },
            Placement {
                id: "b".into(),
                x: 2,
                y: 1,
                w: 4,
                h: 3,
            },
        ],
    };
    let grid = Grid::from_layout(&layout, &ids(&["a", "b", "new"]));

    assert_eq!(grid.rect("gone"), None);
    assert_eq!(
        grid.rect("a"),
        Some(Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        })
    );
    assert_eq!(
        grid.rect("b"),
        Some(Rect {
            x: 4,
            y: 0,
            w: 4,
            h: 3
        })
    );
    assert_eq!(
        grid.rect("new"),
        Some(Rect {
            x: 8,
            y: 0,
            w: 4,
            h: 3
        })
    );
}

#[test]
fn corrupt_toml_falls_back_to_default() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.toml");
    std::fs::write(&path, "[[card]\nid = ").unwrap();

    let layout = load_layout(&path).unwrap();

    assert_eq!(layout, Layout::default());
    assert!(!path.exists());
    let backup = dir.path().join("layout.toml.bak");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "[[card]\nid = ");
}
