use super::*;

const EVEN: Tracks = Tracks::EVEN;

const AREA: Rect = Rect::new(220, 42, 680, 550);

fn all(kind: Kind, n: usize) -> Vec<Rect> {
    (0..n).map(|i| rect(kind, n, i, AREA, &EVEN)).collect()
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x2() && b.x < a.x2() && a.y < b.y2() && b.y < a.y2()
}

#[test]
fn a_remembered_layout_always_fits_the_count() {
    assert_eq!(fit_kind(Kind::Grid, 1), Kind::Single);
    assert_eq!(fit_kind(Kind::Cols, 0), Kind::Single);
    assert_eq!(fit_kind(Kind::Single, 2), Kind::Cols);
    assert_eq!(fit_kind(Kind::Single, 3), Kind::Grid);
    assert_eq!(fit_kind(Kind::Single, 9), Kind::Grid);
    assert_eq!(fit_kind(Kind::Rows, 4), Kind::Rows);
    assert_eq!(fit_kind(Kind::Cols, 3), Kind::Cols);
    for n in 2..=8 {
        let rs: Vec<Rect> = (0..n).map(|i| rect(fit_kind(Kind::Single, n), n, i, AREA, &EVEN)).collect();
        assert!(rs.iter().enumerate().all(|(i, a)| rs.iter().skip(i + 1).all(|b| !overlap(*a, *b))), "n = {n}");
    }
}

#[test]
fn one_pane_is_the_whole_workspace_with_no_frame() {
    assert_eq!(rect(Kind::Single, 1, 0, AREA, &EVEN), AREA);
    assert_eq!(rect(Kind::Grid, 1, 0, AREA, &EVEN), AREA);
    assert_eq!(rect(Kind::Cols, 1, 0, AREA, &EVEN), AREA);
}

#[test]
fn the_automatic_grid_has_ceil_sqrt_columns_and_the_rows_that_follow() {
    let want = [(1, 1, 1), (2, 2, 1), (3, 2, 2), (4, 2, 2), (5, 3, 2), (6, 3, 2), (7, 3, 3), (9, 3, 3), (10, 4, 3), (12, 4, 3), (13, 4, 4), (17, 5, 4)];
    for (n, c, r) in want {
        let k = if n == 1 { Kind::Single } else { Kind::Grid };
        assert_eq!(dims(k, n), (c, r), "n = {n}");
    }
    assert_eq!(dims(Kind::Cols, 5), (5, 1));
    assert_eq!(dims(Kind::Rows, 5), (1, 5));
}

#[test]
fn rectangles_never_overlap_and_stay_inside_the_padding_for_every_count_and_layout() {
    for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
        for n in 2..=12 {
            let rs = all(kind, n);
            let inner = AREA.inset(PAD);
            for (i, r) in rs.iter().enumerate() {
                assert!(r.w > 0 && r.h > 0, "{kind:?} {n} #{i}: {r:?}");
                assert!(r.x >= inner.x && r.y >= inner.y && r.x2() <= inner.x2() && r.y2() <= inner.y2(), "{kind:?} {n} #{i}: {r:?}");
                for (j, s) in rs.iter().enumerate().skip(i + 1) {
                    assert!(!overlap(*r, *s), "{kind:?} {n}: #{i} {r:?} overlaps #{j} {s:?}");
                }
            }
        }
    }
}

#[test]
fn panes_fill_the_padded_area_exactly_and_are_a_gap_apart() {
    let inner = AREA.inset(PAD);
    for n in 2..=12 {
        let rs = all(Kind::Cols, n);
        assert_eq!(rs[0].x, inner.x);
        assert_eq!(rs[n - 1].x2(), inner.x2());
        for w in rs.windows(2) {
            assert_eq!(w[1].x - w[0].x2(), GAP);
            assert_eq!((w[0].y, w[0].h), (inner.y, inner.h));
        }
        let (lo, hi) = rs.iter().fold((i32::MAX, 0), |(lo, hi), r| (lo.min(r.w), hi.max(r.w)));
        assert!(hi - lo <= 1, "n = {n}: {lo}..{hi}");
        let rs = all(Kind::Rows, n);
        assert_eq!(rs[0].y, inner.y);
        assert_eq!(rs[n - 1].y2(), inner.y2());
        assert!(rs.windows(2).all(|w| w[1].y - w[0].y2() == GAP && w[0].x == inner.x && w[0].w == inner.w));
    }
}

#[test]
fn a_grid_of_five_is_two_rows_the_last_with_what_is_left() {
    let rs = all(Kind::Grid, 5);
    let inner = AREA.inset(PAD);
    assert_eq!(rs[0].y, rs[1].y);
    assert_eq!(rs[1].y, rs[2].y);
    assert_eq!(rs[3].y, rs[4].y);
    assert!(rs[3].y > rs[0].y2());
    assert_eq!((rs[3].x, rs[4].x2()), (inner.x, inner.x2()));
    assert_eq!(rs[4].x - rs[3].x2(), GAP);
    let rs = all(Kind::Grid, 3);
    assert_eq!((rs[2].x, rs[2].x2()), (inner.x, inner.x2()));
}

#[test]
fn a_split_picks_the_direction_first_and_the_grid_when_directions_mix() {
    assert_eq!(after_split(Kind::Single, 1, Dir::Cols), Kind::Cols);
    assert_eq!(after_split(Kind::Single, 1, Dir::Rows), Kind::Rows);
    assert_eq!(after_split(Kind::Single, 1, Dir::Auto), Kind::Cols);
    assert_eq!(after_split(Kind::Cols, 2, Dir::Cols), Kind::Cols);
    assert_eq!(after_split(Kind::Rows, 3, Dir::Rows), Kind::Rows);
    assert_eq!(after_split(Kind::Cols, 2, Dir::Rows), Kind::Grid);
    assert_eq!(after_split(Kind::Rows, 2, Dir::Cols), Kind::Grid);
    assert_eq!(after_split(Kind::Cols, 2, Dir::Auto), Kind::Grid);
    assert_eq!(after_split(Kind::Rows, 2, Dir::Auto), Kind::Grid);
    assert_eq!(after_split(Kind::Grid, 4, Dir::Auto), Kind::Grid);
    assert_eq!(after_split(Kind::Grid, 4, Dir::Cols), Kind::Grid);
    assert_eq!(after_split(Kind::Grid, 4, Dir::Rows), Kind::Grid);
    let (mut kind, mut n) = (Kind::Single, 1);
    let mut seen = vec![];
    for _ in 0..6 {
        kind = after_split(kind, n, Dir::Auto);
        n += 1;
        seen.push(kind);
    }
    assert_eq!(seen, [Kind::Cols, Kind::Grid, Kind::Grid, Kind::Grid, Kind::Grid, Kind::Grid]);
}

#[test]
fn closing_leaves_single_for_one_pane_and_columns_for_a_grid_of_two() {
    assert_eq!(after_remove(Kind::Cols, 1), Kind::Single);
    assert_eq!(after_remove(Kind::Grid, 1), Kind::Single);
    assert_eq!(after_remove(Kind::Grid, 2), Kind::Cols);
    assert_eq!(after_remove(Kind::Grid, 3), Kind::Grid);
    assert_eq!(after_remove(Kind::Rows, 2), Kind::Rows);
    assert_eq!(after_remove(Kind::Cols, 4), Kind::Cols);
}

#[test]
fn cycling_wraps_both_ways_and_focus_goes_to_the_pane_before_the_closed_one() {
    assert_eq!(cycle(0, 3, 1), 1);
    assert_eq!(cycle(2, 3, 1), 0);
    assert_eq!(cycle(0, 3, -1), 2);
    assert_eq!(cycle(1, 3, -1), 0);
    assert_eq!(cycle(0, 1, 1), 0);
    assert_eq!(cycle(0, 0, 1), 0);
    assert_eq!(focus_after_remove(0), 0);
    assert_eq!(focus_after_remove(1), 0);
    assert_eq!(focus_after_remove(4), 3);
}

#[test]
fn the_pane_under_a_point_is_found_and_the_gaps_belong_to_none() {
    let rs = all(Kind::Grid, 5);
    for (i, r) in rs.iter().enumerate() {
        assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, r.x as f32 + 1.0, r.y as f32 + 1.0), Some(i));
        assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, r.x2() as f32 - 0.5, r.y2() as f32 - 0.5), Some(i));
    }
    let gap_x = rs[0].x2() as f32 + 2.0;
    assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, gap_x, rs[0].y as f32 + 5.0), None);
    assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, AREA.x as f32 + 2.0, AREA.y as f32 + 2.0), None);
    assert_eq!(at(Kind::Grid, 5, AREA, &EVEN, 0.0, 0.0), None);
    assert_eq!(at(Kind::Single, 1, AREA, &EVEN, AREA.x as f32 + 1.0, AREA.y as f32 + 1.0), Some(0));
}

#[test]
fn a_split_is_refused_when_a_pane_would_be_too_small() {
    let (min_w, min_h) = (200, 100);
    assert!(fits(Kind::Cols, 3, AREA, &EVEN, min_w, min_h));
    assert!(!fits(Kind::Cols, 4, AREA, &EVEN, min_w, min_h));
    assert!(fits(Kind::Rows, 4, AREA, &EVEN, min_w, min_h));
    assert!(!fits(Kind::Rows, 6, AREA, &EVEN, min_w, min_h));
    assert!(fits(Kind::Grid, 9, AREA, &EVEN, min_w, min_h));
    assert!(!fits(Kind::Grid, 10, AREA, &EVEN, min_w, min_h));
}

#[test]
fn a_pane_of_exactly_the_minimum_is_allowed() {
    for (kind, n) in [(Kind::Cols, 3), (Kind::Rows, 4), (Kind::Grid, 5), (Kind::Grid, 9)] {
        let min_w = (0..n).map(|i| rect(kind, n, i, AREA, &EVEN).w).min().unwrap();
        let min_h = (0..n).map(|i| rect(kind, n, i, AREA, &EVEN).h).min().unwrap();
        assert!(fits(kind, n, AREA, &EVEN, min_w, min_h), "{kind:?} {n}: exactly the smallest");
        assert!(!fits(kind, n, AREA, &EVEN, min_w + 1, min_h), "{kind:?} {n}: one pixel wider");
        assert!(!fits(kind, n, AREA, &EVEN, min_w, min_h + 1), "{kind:?} {n}: one pixel taller");
    }
}

#[test]
fn the_cross_sits_at_the_top_right_inside_the_pane() {
    let r = rect(Kind::Cols, 2, 1, AREA, &EVEN);
    let b = close_box(r);
    assert_eq!((b.w, b.h), (CLOSE, CLOSE));
    assert_eq!((b.y - r.y, r.x2() - b.x2()), (7, 9));
    assert!(b.x > r.x && b.x2() < r.x2());
}

#[test]
fn the_grid_of_a_pane_follows_its_margins_and_is_never_smaller_than_two_by_two() {
    let r = Rect::new(100, 50, 400, 300);
    let g = grid(r, (11, 7, 11, 7), 9, 19);
    assert_eq!((g.x, g.y), (111, 57));
    assert_eq!((g.cols, g.rows), ((400 - 22) / 9, (300 - 14) / 19));
    assert_eq!(grid(Rect::new(0, 0, 10, 10), (11, 7, 11, 7), 9, 19), Grid { x: 11, y: 7, cols: 2, rows: 2 });
}

fn sized(kind: Kind, n: usize, t: &Tracks) -> Vec<Rect> {
    (0..n).map(|i| rect(kind, n, i, AREA, t)).collect()
}

fn sound(kind: Kind, n: usize, t: &Tracks) {
    let rs = sized(kind, n, t);
    let inner = AREA.inset(PAD);
    for (i, r) in rs.iter().enumerate() {
        assert!(r.w > 0 && r.h > 0, "{kind:?} {n} #{i}: {r:?}");
        assert!(r.x >= inner.x && r.y >= inner.y && r.x2() <= inner.x2() && r.y2() <= inner.y2(), "{kind:?} {n} #{i}: {r:?}");
        for (j, s) in rs.iter().enumerate().skip(i + 1) {
            assert!(!overlap(*r, *s), "{kind:?} {n}: #{i} {r:?} overlaps #{j} {s:?}");
        }
    }
    let panes: i64 = rs.iter().map(|r| r.w as i64 * r.h as i64).sum();
    let tr = t.resolved(kind, n);
    let mut gaps = 0i64;
    for (i, nd) in tr.node.iter().enumerate().take(tr.node_count()) {
        if nd.dir != LEAF {
            let axis = if nd.dir == COLS { Axis::Cols } else { Axis::Rows };
            for k in 0..nd.kids - 1 {
                let g = t.gap(kind, n, AREA, Edge { axis, node: i as u8, k }).unwrap();
                gaps += g.w as i64 * g.h as i64;
            }
        }
    }
    assert_eq!(panes + gaps, inner.w as i64 * inner.h as i64, "{kind:?} {n}: the panes and the gaps fill the padded area");
}

fn four() -> Tracks {
    let mut t = EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Rows));
    assert!(t.split(Kind::Rows, 2, 0, Axis::Cols));
    assert!(t.split(Kind::Rows, 3, 2, Axis::Cols));
    t
}

#[test]
fn a_split_makes_a_tree_with_the_new_pane_after_the_one_it_splits() {
    let t = four();
    assert_eq!(t.leaves, 4);
    let rs = sized(Kind::Grid, 4, &t);
    assert!(rs[0].x < rs[1].x && rs[0].y == rs[1].y && rs[2].x < rs[3].x && rs[2].y == rs[3].y && rs[2].y > rs[0].y2());
    sound(Kind::Grid, 4, &t);
    let mut d = t;
    d.normalize(Kind::Grid, 4);
    assert_eq!(d, EVEN);
    assert_eq!(sized(Kind::Grid, 4, &EVEN), rs);
}

#[test]
fn a_boundary_moves_only_the_panes_of_its_own_container() {
    let mut t = four();
    let before = sized(Kind::Grid, 4, &t);
    let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
    let to = before[0].x2() + 80;
    assert!(drag(&mut t, Kind::Grid, 4, AREA, e, to, 50));
    let after = sized(Kind::Grid, 4, &t);
    assert_eq!(after[0].x2(), to);
    assert_eq!(after[1].x2(), before[1].x2());
    assert_eq!((after[2], after[3]), (before[2], before[3]), "the other row did not change");
    assert_eq!((after[0].y, after[0].h), (before[0].y, before[0].h), "nor did the heights");
    sound(Kind::Grid, 4, &t);
    let e2 = Edge { axis: Axis::Cols, node: 4, k: 0 };
    assert!(drag(&mut t, Kind::Grid, 4, AREA, e2, before[2].x2() - 60, 50));
    let last = sized(Kind::Grid, 4, &t);
    assert_eq!((last[0], last[1]), (after[0], after[1]));
    assert_eq!(last[2].x2(), before[2].x2() - 60);
    sound(Kind::Grid, 4, &t);
}

#[test]
fn a_pane_can_be_taller_without_its_neighbour_when_the_split_was_made_by_columns() {
    let mut t = EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
    assert!(t.split(Kind::Cols, 2, 0, Axis::Rows));
    assert!(t.split(Kind::Cols, 3, 2, Axis::Rows));
    let before = sized(Kind::Grid, 4, &t);
    assert!(before[0].x == before[1].x && before[2].x == before[3].x && before[2].x > before[0].x2());
    let e = Edge { axis: Axis::Rows, node: 1, k: 0 };
    assert!(drag(&mut t, Kind::Grid, 4, AREA, e, before[0].y2() + 60, 50));
    let after = sized(Kind::Grid, 4, &t);
    assert_eq!(after[0].y2(), before[0].y2() + 60);
    assert_eq!((after[2], after[3]), (before[2], before[3]), "the other column's heights did not change");
    sound(Kind::Grid, 4, &t);
}

#[test]
fn a_drag_keeps_the_minimum_of_the_panes_inside_a_child() {
    let mut t = EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
    assert!(t.split(Kind::Cols, 2, 1, Axis::Rows));
    let e = Edge { axis: Axis::Cols, node: 0, k: 0 };
    assert!(drag(&mut t, Kind::Cols, 3, AREA, e, AREA.x2() + 900, 50));
    assert!(sized(Kind::Cols, 3, &t)[1].w >= 50, "the container on the right keeps the width of a pane");
    assert_eq!(t.minlen(t.kid(0, 1), Axis::Rows, 50), 50 * 2 + GAP, "two rows and the gap between them");
    assert_eq!(t.minlen(t.kid(0, 1), Axis::Cols, 50), 50, "a column of rows is as wide as one pane");
    sound(Kind::Cols, 3, &t);
}

#[test]
fn splitting_a_pane_of_columns_the_same_way_adds_a_brother_and_the_other_way_a_container() {
    let mut t = EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
    assert!(t.split(Kind::Cols, 2, 0, Axis::Cols));
    assert_eq!(t.node_count(), 4, "one container with three panes");
    assert_eq!(t.node[0].kids, 3);
    assert!(t.split(Kind::Cols, 3, 1, Axis::Rows));
    assert_eq!(t.leaves, 4);
    assert_eq!(t.node_count(), 6, "a container of three: one pane, a container of two, one pane");
    let rs = sized(Kind::Cols, 4, &t);
    let (a, b) = (rs[0].w, rs[3].w);
    assert!((a - b).abs() <= 1 && (rs[1].w - a).abs() <= 1, "{rs:?}");
    sound(Kind::Cols, 4, &t);
    let mut t = EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Cols));
    let e = Edge { axis: Axis::Cols, node: 0, k: 0 };
    assert!(drag(&mut t, Kind::Cols, 2, AREA, e, AREA.x + 100, 50));
    let before = sized(Kind::Cols, 2, &t);
    assert!(t.split(Kind::Cols, 2, 1, Axis::Cols));
    let after = sized(Kind::Cols, 3, &t);
    assert!((after[0].w - before[0].w).abs() <= GAP, "{after:?} {before:?}");
    assert!((after[1].w + GAP + after[2].w - before[1].w).abs() <= 1 && (after[1].w - after[2].w).abs() <= GAP + 1);
}

#[test]
fn a_split_stops_at_the_most_panes() {
    let mut t = Tracks::default_for(Kind::Cols, MAX_LEAVES);
    assert!(!t.split(Kind::Cols, MAX_LEAVES, 0, Axis::Rows));
    assert!(!EVEN.clone().split(Kind::Cols, 3, 3, Axis::Cols), "there is no pane 3 of 3");
    for n in 2..=MAX_LEAVES {
        sound(Kind::Grid, n, &EVEN);
    }
    assert_eq!(t.leaves as usize, MAX_LEAVES);
    t.normalize(Kind::Cols, MAX_LEAVES);
    assert_eq!(t, EVEN);
}

#[test]
fn the_default_of_each_kind_is_laid_out_without_overlap_for_every_count() {
    for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
        for n in 2..=12 {
            sound(kind, n, &EVEN);
        }
    }
    let rs = sized(Kind::Cols, 3, &EVEN);
    assert_eq!(rs.iter().map(|r| r.w).sum::<i32>() + 2 * GAP, AREA.inset(PAD).w);
}

#[test]
fn a_tree_for_another_count_is_the_default() {
    let t = four();
    assert_eq!(sized(Kind::Grid, 5, &t), sized(Kind::Grid, 5, &EVEN), "a window joined");
    assert_eq!(sized(Kind::Grid, 3, &t), sized(Kind::Grid, 3, &EVEN), "a window left");
}

#[test]
fn the_gap_under_the_pointer_is_its_boundary() {
    let t = four();
    let rs = sized(Kind::Grid, 4, &t);
    let top = rs[0];
    let gx = top.x2() as f32 + 2.0;
    assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, gx, top.y as f32 + 5.0), Some(Edge { axis: Axis::Cols, node: 1, k: 0 }));
    let low = rs[2];
    assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, low.x2() as f32 + 2.0, low.y as f32 + 5.0), Some(Edge { axis: Axis::Cols, node: 4, k: 0 }));
    let gy = top.y2() as f32 + 2.0;
    assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, top.x as f32 + 5.0, gy), Some(Edge { axis: Axis::Rows, node: 0, k: 0 }));
    assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, top.x as f32 + 5.0, top.y as f32 + 5.0), None);
    assert_eq!(edge_at(Kind::Grid, 4, AREA, &t, AREA.x as f32 + 2.0, AREA.y as f32 + 2.0), None);
    assert_eq!(edge_at(Kind::Single, 1, AREA, &EVEN, gx, gy), None);
    let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
    let l = edge_line(Kind::Grid, 4, AREA, &t, e).unwrap();
    assert_eq!((l.w, l.y, l.h), (2, top.y, top.h));
    assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, e), Some(top.x2()));
    assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, Edge { axis: Axis::Cols, node: 1, k: 1 }), None, "no boundary after the last");
    assert_eq!(edge_pos(Kind::Grid, 4, AREA, &t, Edge { axis: Axis::Rows, node: 1, k: 0 }), None, "node 1 is a container of columns");
}

#[test]
fn growing_a_pane_takes_from_the_brothers_of_the_nearest_container_along_the_axis() {
    let mut t = four();
    let before = sized(Kind::Grid, 4, &t);
    assert!(grow(&mut t, Kind::Grid, 4, 0, AREA, (Axis::Cols, 1), 50));
    let a = sized(Kind::Grid, 4, &t);
    assert!(a[0].w > before[0].w && a[1].w < before[1].w);
    assert_eq!((a[2], a[3]), (before[2], before[3]));
    assert!(grow(&mut t, Kind::Grid, 4, 0, AREA, (Axis::Rows, 1), 50));
    let b = sized(Kind::Grid, 4, &t);
    assert!(b[0].h > a[0].h && b[2].h < a[2].h && b[1].h == b[0].h);
    sound(Kind::Grid, 4, &t);
    let mut r = EVEN;
    assert!(!grow(&mut r, Kind::Rows, 3, 1, AREA, (Axis::Cols, 1), 50));
    let mut t = four();
    for _ in 0..100 {
        grow(&mut t, Kind::Grid, 4, 0, AREA, (Axis::Cols, -1), 50);
    }
    assert!(sized(Kind::Grid, 4, &t)[0].w >= 50);
    sound(Kind::Grid, 4, &t);
}

#[test]
fn evening_gives_the_weights_back() {
    let mut t = four();
    let e = Edge { axis: Axis::Cols, node: 1, k: 0 };
    assert!(!t.even_edge(Kind::Grid, 4, e), "alike already (and it is the default)");
    assert!(drag(&mut t, Kind::Grid, 4, AREA, e, AREA.x + 100, 50));
    assert!(t.uneven());
    let rs = sized(Kind::Grid, 4, &t);
    assert!(t.even_edge(Kind::Grid, 4, e));
    assert_eq!(t, EVEN, "the tree is the default again");
    assert_ne!(sized(Kind::Grid, 4, &t)[0], rs[0]);
    let mut t = four();
    assert!(drag(&mut t, Kind::Grid, 4, AREA, e, AREA.x + 100, 50));
    assert!(drag(&mut t, Kind::Grid, 4, AREA, Edge { axis: Axis::Rows, node: 0, k: 0 }, AREA.y + 100, 50));
    t.even_all(Kind::Grid, 4);
    assert_eq!(t, EVEN);
    let mut t = Tracks::EVEN;
    assert!(t.split(Kind::Single, 1, 0, Axis::Rows));
    assert!(t.split(Kind::Rows, 2, 0, Axis::Cols));
    t.even_all(Kind::Rows, 3);
    assert!(t.uneven());
}

#[test]
fn a_tree_is_written_and_read_back_and_a_bad_text_is_none() {
    let mut t = four();
    assert!(drag(&mut t, Kind::Grid, 4, AREA, Edge { axis: Axis::Cols, node: 1, k: 0 }, AREA.x + 120, 50));
    let mut s = String::new();
    t.write(&mut s);
    assert_eq!(Tracks::read(&s), Some(t), "{s}");
    let mut none = String::new();
    EVEN.write(&mut none);
    assert_eq!(none, "");
    for bad in ["", "l5", "c5:2,l1", "c5:1,l1", "c5:2,l1,l1,l1", "c0:2,l1,l1", "x1", "c5:2,l1,l", "r5:2,l1,c5:2,l1", "c5:99,l1"] {
        assert_eq!(Tracks::read(bad), None, "{bad:?}");
    }
    assert!(Tracks::read("c5:2,l1,r7:2,l3,l4").is_some());
}

#[test]
fn many_splits_drags_and_steps_keep_every_layout_sound() {
    let mut x = 0x2545_f491u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    for _ in 0..40 {
        let (mut kind, mut n, mut t) = (Kind::Single, 1usize, EVEN);
        for _ in 0..60 {
            match next() % 5 {
                0 | 1 if n < 9 => {
                    let axis = if next() % 2 == 0 { Axis::Cols } else { Axis::Rows };
                    let i = next() as usize % n;
                    let dir = if axis == Axis::Cols { Dir::Cols } else { Dir::Rows };
                    let next_kind = after_split(kind, n, dir);
                    if t.split(kind, n, i, axis) {
                        (kind, n) = (next_kind, n + 1);
                        t.normalize(kind, n);
                    }
                }
                2 => {
                    let tr = t.resolved(fit_kind(kind, n), n);
                    let conts: Vec<usize> = (0..tr.node_count()).filter(|&i| tr.node[i].dir != LEAF).collect();
                    if let Some(&c) = conts.get(next() as usize % conts.len().max(1)) {
                        let axis = if tr.node[c].dir == COLS { Axis::Cols } else { Axis::Rows };
                        let k = next() as u8 % (tr.node[c].kids - 1);
                        drag(&mut t, fit_kind(kind, n), n, AREA, Edge { axis, node: c as u8, k }, (next() % 700) as i32 + 200, 30);
                    }
                }
                3 if n > 1 => {
                    let axis = if next() % 2 == 0 { Axis::Cols } else { Axis::Rows };
                    grow(&mut t, fit_kind(kind, n), n, next() as usize % n, AREA, (axis, if next() % 2 == 0 { 1 } else { -1 }), 30);
                }
                _ => {}
            }
            if n > 1 {
                sound(fit_kind(kind, n), n, &t);
            }
        }
    }
}
