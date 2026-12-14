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
fn only_the_last_pane_of_a_grid_spans_the_empty_cells() {
    assert_eq!(span(Kind::Grid, 5, 4), 2);
    assert_eq!(span(Kind::Grid, 5, 3), 1);
    assert_eq!(span(Kind::Grid, 7, 6), 3);
    assert_eq!(span(Kind::Grid, 3, 2), 2);
    assert_eq!(span(Kind::Grid, 4, 3), 1);
    assert_eq!(span(Kind::Grid, 6, 5), 1);
    assert_eq!(span(Kind::Grid, 10, 9), 3);
    assert_eq!(span(Kind::Grid, 12, 11), 1);
    for n in 1..=12 {
        for kind in [Kind::Cols, Kind::Rows] {
            assert!((0..n).all(|i| span(kind, n, i) == 1), "{kind:?} {n}");
        }
    }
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
fn a_grid_of_five_is_two_rows_the_last_pane_filling_the_bottom_right() {
    let rs = all(Kind::Grid, 5);
    let inner = AREA.inset(PAD);
    assert_eq!(rs[0].y, rs[1].y);
    assert_eq!(rs[1].y, rs[2].y);
    assert_eq!(rs[3].y, rs[4].y);
    assert!(rs[3].y > rs[0].y2());
    assert_eq!(rs[3].x, rs[0].x);
    assert_eq!(rs[4].x2(), inner.x2());
    assert_eq!(rs[4].x - rs[3].x2(), GAP);
    assert_eq!(rs[4].x, rs[1].x);
    assert_eq!(rs[4].w, rs[1].w + GAP + rs[2].w);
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
    let area: i64 = rs.iter().map(|r| r.w as i64 * r.h as i64).sum();
    let (c, r) = dims(kind, n);
    let (g, w, h) = (GAP as i64, inner.w as i64, inner.h as i64);
    let gaps = (c as i64 - 1) * g * h + (r as i64 - 1) * g * w - (c as i64 - 1) * (r as i64 - 1) * g * g;
    let spanned = (span(kind, n, n - 1) as i64 - 1) * g * rs[n - 1].h as i64;
    assert_eq!(area, w * h - gaps + spanned, "{kind:?} {n}: the panes and the gaps fill the padded area");
}

#[test]
fn even_tracks_are_the_layout_there_was_before_sizes() {
    for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
        for n in 2..=17 {
            let (c, r) = dims(kind, n);
            let inner = AREA.inset(PAD);
            let (aw, ah) = (inner.w - (c as i32 - 1) * GAP, inner.h - (r as i32 - 1) * GAP);
            for i in 0..n {
                let (col, row, s) = ((i % c) as i32, (i / c) as i32, span(kind, n, i) as i32);
                let x0 = inner.x + col * GAP + col * aw / c as i32;
                let x1 = inner.x + (col + s - 1) * GAP + (col + s) * aw / c as i32;
                let y0 = inner.y + row * GAP + row * ah / r as i32;
                let y1 = inner.y + row * GAP + (row + 1) * ah / r as i32;
                assert_eq!(rect(kind, n, i, AREA, &EVEN), Rect::new(x0, y0, x1 - x0, y1 - y0), "{kind:?} {n} #{i}");
            }
            sound(kind, n, &EVEN);
        }
    }
}

#[test]
fn dragging_a_boundary_moves_it_to_the_pixel_and_leaves_the_other_tracks_alone() {
    let mut t = EVEN;
    let before = sized(Kind::Cols, 3, &t);
    let e = Edge { axis: Axis::Cols, k: 0 };
    let to = before[0].x2() + 80;
    assert!(drag(&mut t, Kind::Cols, 3, AREA, e, to, 50));
    let after = sized(Kind::Cols, 3, &t);
    assert_eq!(after[0].x2(), to, "the gap starts where it was dragged");
    assert_eq!(after[1].x2(), before[1].x2(), "the boundary after the next pane did not move");
    assert_eq!(after[2], before[2]);
    assert_eq!(edge_pos(Kind::Cols, 3, AREA, &t, e), Some(to));
    assert_eq!(edge_pos(Kind::Cols, 3, AREA, &t, Edge { axis: Axis::Cols, k: 2 }), None, "no boundary after the last");
    assert_eq!(edge_pos(Kind::Cols, 3, AREA, &t, Edge { axis: Axis::Rows, k: 0 }), None, "one row: no row boundary");
    sound(Kind::Cols, 3, &t);
    assert!(drag(&mut t, Kind::Cols, 3, AREA, e, AREA.x2() + 500, 50));
    assert_eq!(sized(Kind::Cols, 3, &t)[1].w, 50);
    assert!(!drag(&mut t, Kind::Cols, 3, AREA, e, AREA.x2() + 900, 50));
    assert!(drag(&mut t, Kind::Cols, 3, AREA, e, -1000, 50));
    assert_eq!(sized(Kind::Cols, 3, &t)[0].w, 50);
    let mut t = EVEN;
    let e = Edge { axis: Axis::Rows, k: 1 };
    let to = sized(Kind::Rows, 3, &t)[1].y2() - 40;
    assert!(drag(&mut t, Kind::Rows, 3, AREA, e, to, 60));
    assert_eq!(sized(Kind::Rows, 3, &t)[1].y2(), to);
    sound(Kind::Rows, 3, &t);
    assert!(!drag(&mut t, Kind::Rows, 3, AREA, Edge { axis: Axis::Rows, k: 2 }, 300, 60));
    assert!(!drag(&mut t, Kind::Rows, 3, AREA, Edge { axis: Axis::Cols, k: 0 }, 300, 60));
}

#[test]
fn a_track_already_under_the_minimum_does_not_shrink() {
    let mut t = EVEN;
    let e = Edge { axis: Axis::Cols, k: 0 };
    let rs = sized(Kind::Cols, 3, &t);
    assert!(!drag(&mut t, Kind::Cols, 3, AREA, e, rs[0].x2() - 30, 300), "the first would shrink");
    assert!(!drag(&mut t, Kind::Cols, 3, AREA, e, rs[0].x2() + 30, 300), "the second would shrink");
    assert_eq!(t, EVEN);
}

#[test]
fn sizes_are_proportions_when_the_window_changes_size() {
    let mut t = EVEN;
    let rs = sized(Kind::Cols, 2, &t);
    assert!(drag(&mut t, Kind::Cols, 2, AREA, Edge { axis: Axis::Cols, k: 0 }, rs[0].x + (rs[0].w + rs[1].w) / 4, 20));
    let wide = Rect::new(0, 0, AREA.w * 2 + 2 * PAD, AREA.h);
    let (a, b) = (rect(Kind::Cols, 2, 0, AREA, &t).w, rect(Kind::Cols, 2, 1, AREA, &t).w);
    let (a2, b2) = (rect(Kind::Cols, 2, 0, wide, &t).w, rect(Kind::Cols, 2, 1, wide, &t).w);
    assert!((a2 as f32 / (a2 + b2) as f32 - a as f32 / (a + b) as f32).abs() < 0.01, "{a}:{b} became {a2}:{b2}");
    assert!(a * 2 < b, "a quarter and three quarters");
}

#[test]
fn another_count_of_tracks_is_shared_evenly() {
    let mut t = EVEN;
    assert!(drag(&mut t, Kind::Cols, 2, AREA, Edge { axis: Axis::Cols, k: 0 }, AREA.x + 150, 20));
    assert!(t.sized(Axis::Cols, 2) && !t.sized(Axis::Cols, 3));
    assert_eq!(sized(Kind::Cols, 3, &t), sized(Kind::Cols, 3, &EVEN));
    let (g, even) = (sized(Kind::Grid, 3, &t), sized(Kind::Grid, 3, &EVEN));
    assert_eq!(g[0].x2(), AREA.x + 150);
    assert_eq!((g[0].y2(), g[2].h), (even[0].y2(), even[2].h));
    assert!(t.uneven());
    t.even(Axis::Cols);
    assert_eq!(t, EVEN);
    assert!(!t.uneven());
}

#[test]
fn the_last_pane_of_a_grid_follows_the_columns_it_spans() {
    let mut t = EVEN;
    let base = sized(Kind::Grid, 5, &t);
    assert!(drag(&mut t, Kind::Grid, 5, AREA, Edge { axis: Axis::Cols, k: 0 }, base[0].x2() + 60, 40));
    assert!(drag(&mut t, Kind::Grid, 5, AREA, Edge { axis: Axis::Cols, k: 1 }, base[1].x2() - 20, 40));
    assert!(drag(&mut t, Kind::Grid, 5, AREA, Edge { axis: Axis::Rows, k: 0 }, base[0].y2() + 70, 40));
    let rs = sized(Kind::Grid, 5, &t);
    sound(Kind::Grid, 5, &t);
    assert_eq!(rs[4].x, rs[1].x, "it starts at the second column");
    assert_eq!(rs[4].x2(), rs[2].x2(), "and ends with the third");
    assert_eq!(rs[3].x2(), rs[0].x2(), "the pane under the first column is as wide as it");
    assert_eq!(rs[0].y2(), base[0].y2() + 70);
}

#[test]
fn the_gap_under_the_pointer_is_its_boundary_and_a_spanned_one_is_the_panes() {
    let t = EVEN;
    let rs = sized(Kind::Grid, 5, &t);
    let (col0, col1, row0) = ((rs[0].x2() + 2) as f32, (rs[1].x2() + 2) as f32, (rs[0].y2() + 2) as f32);
    let c0 = Some(Edge { axis: Axis::Cols, k: 0 });
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, col0, rs[0].y as f32 + 9.0), c0);
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, col0, rs[3].y as f32 + 9.0), c0);
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, col1, rs[1].y as f32 + 9.0), Some(Edge { axis: Axis::Cols, k: 1 }));
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, col1, rs[4].y as f32 + 9.0), None);
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, rs[2].x as f32 + 9.0, row0), Some(Edge { axis: Axis::Rows, k: 0 }));
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, col0, row0), c0);
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, rs[0].x as f32 + 9.0, rs[0].y as f32 + 9.0), None);
    assert_eq!(edge_at(Kind::Grid, 5, AREA, &t, AREA.x as f32 + 2.0, rs[0].y as f32 + 9.0), None);
    assert_eq!(edge_at(Kind::Single, 1, AREA, &t, col0, row0), None);
    let l = edge_line(Kind::Grid, 5, AREA, &t, Edge { axis: Axis::Cols, k: 0 }).unwrap();
    assert_eq!((l.x, l.w, l.y, l.y2()), (rs[0].x2() + GAP / 2 - 1, 2, rs[0].y, rs[3].y2()));
    let l = edge_line(Kind::Grid, 5, AREA, &t, Edge { axis: Axis::Cols, k: 1 }).unwrap();
    assert_eq!((l.y, l.y2()), (rs[1].y, rs[1].y2()), "it stops above the pane that spans it");
    let l = edge_line(Kind::Grid, 5, AREA, &t, Edge { axis: Axis::Rows, k: 0 }).unwrap();
    assert_eq!((l.y, l.h, l.x, l.x2()), (rs[0].y2() + GAP / 2 - 1, 2, rs[0].x, rs[2].x2()));
}

#[test]
fn growing_takes_from_the_others_in_proportion_and_never_below_the_minimum() {
    let mut t = EVEN;
    let min = 60;
    let before = sized(Kind::Cols, 3, &t);
    assert!(grow(&mut t, Kind::Cols, 3, 1, AREA, (Axis::Cols, 1), min));
    let after = sized(Kind::Cols, 3, &t);
    let step = (before.iter().map(|r| r.w).sum::<i32>() / STEP_DIV).max(1);
    assert!((after[1].w - (before[1].w + step)).abs() <= 1, "a step wider (and the pixel the others' shares rounded away)");
    assert!((after[0].w - after[2].w).abs() <= 1, "the two others gave the same");
    sound(Kind::Cols, 3, &t);
    for _ in 0..40 {
        grow(&mut t, Kind::Cols, 3, 1, AREA, (Axis::Cols, 1), min);
    }
    let rs = sized(Kind::Cols, 3, &t);
    assert_eq!((rs[0].w, rs[2].w), (min, min));
    assert!(!grow(&mut t, Kind::Cols, 3, 1, AREA, (Axis::Cols, 1), min));
    sound(Kind::Cols, 3, &t);
    for _ in 0..40 {
        grow(&mut t, Kind::Cols, 3, 1, AREA, (Axis::Cols, -1), min);
    }
    assert_eq!(sized(Kind::Cols, 3, &t)[1].w, min);
    sound(Kind::Cols, 3, &t);
    assert!(!grow(&mut t, Kind::Cols, 3, 1, AREA, (Axis::Rows, 1), min));
    let mut g = EVEN;
    assert!(!grow(&mut g, Kind::Grid, 3, 2, AREA, (Axis::Cols, 1), min), "the last of three spans both columns");
    assert!(grow(&mut g, Kind::Grid, 3, 2, AREA, (Axis::Rows, 1), min));
    sound(Kind::Grid, 3, &g);
}

#[test]
fn a_split_of_a_resized_axis_halves_the_window_it_splits() {
    let mut t = EVEN;
    assert!(drag(&mut t, Kind::Cols, 2, AREA, Edge { axis: Axis::Cols, k: 0 }, AREA.x + 400, 20));
    let w = t.w[0];
    t.split(Axis::Cols, 2, 0);
    assert!(t.sized(Axis::Cols, 3));
    assert_eq!(t.w[0][0] + t.w[0][1], w[0], "the first column is halved");
    assert_eq!(t.w[0][2], w[1], "the second keeps its size");
    sound(Kind::Cols, 3, &t);
    let mut e = EVEN;
    e.split(Axis::Cols, 2, 0);
    assert_eq!(e, EVEN);
}

#[test]
fn many_drags_and_steps_keep_every_layout_sound() {
    let mut seed = 7u32;
    let mut next = |m: i32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 8) as i32 % m.max(1)
    };
    for kind in [Kind::Cols, Kind::Rows, Kind::Grid] {
        for n in 2..=10 {
            let mut t = EVEN;
            let (c, r) = dims(kind, n);
            for _ in 0..30 {
                let a = if next(2) == 0 { Axis::Cols } else { Axis::Rows };
                if next(2) == 0 {
                    let count = if a == Axis::Cols { c } else { r };
                    if count < 2 {
                        continue;
                    }
                    let e = Edge { axis: a, k: next(count as i32 - 1) as usize };
                    let (o, len) = if a == Axis::Cols { (AREA.x, AREA.w) } else { (AREA.y, AREA.h) };
                    drag(&mut t, kind, n, AREA, e, o + next(len), 24);
                } else {
                    grow(&mut t, kind, n, next(n as i32) as usize, AREA, (a, if next(2) == 0 { 1 } else { -1 }), 24);
                }
                sound(kind, n, &t);
            }
        }
    }
}
