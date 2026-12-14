use super::*;

fn rows(n: usize) -> Vec<Entry> {
    (0..n).map(|win| Entry::Row { win, grouped: false }).collect()
}

#[test]
fn rows_and_the_plus_are_found_where_they_are_drawn() {
    let e = rows(3);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let n = lay.rect(1);
    assert_eq!(lay.hit((n.0 + 10) as f32, (n.1 + 5) as f32), Some(Part::Row(1)));
    let c = close_box(n);
    assert_eq!(lay.hit((c.0 + 3) as f32, (c.1 + 3) as f32), Some(Part::Close(1)));
    let b = lay.new_box();
    assert_eq!(lay.hit((b.0 + 3) as f32, (b.1 + 3) as f32), Some(Part::New));
    let g = lay.group_box().unwrap();
    assert_eq!(lay.hit((g.0 + 3) as f32, (g.1 + 3) as f32), Some(Part::NewGroup));
    assert_eq!((g.0 - (b.0 + b.2), g.1, g.2, g.3), (2, b.1, b.2, b.3));
    assert_eq!(g.0 + g.2, 220 - 6, "6 px from the panel's edge");
    assert!(Layout::Top { x0: 118, x1: 900, entries: &e, groups: &[], first: 0 }.group_box().is_none());
    assert_eq!(lay.hit(2.0, (n.1 + 5) as f32), None);
    let few = rows(1);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &few };
    assert_eq!(lay.hit((n.0 + 10) as f32, (n.1 + 5) as f32), None);
}

#[test]
fn groups_list_their_windows_after_the_header_and_the_rest_last() {
    let wg = [Some(0), Some(1), Some(0), None, Some(1)];
    let e = entries(&wg, &[false, true], &[1; 5], None);
    assert_eq!(
        e,
        [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 2, grouped: true }, Entry::Head(1), Entry::Row { win: 3, grouped: false }]
    );
    assert_eq!(entries(&[None, None], &[], &[1, 1], None), rows(2));
    assert_eq!(entries(&[], &[false], &[], None), [Entry::Head(0)], "an empty group still has its header");
}

#[test]
fn a_window_with_several_panes_is_followed_by_a_row_for_each() {
    let e = entries(&[Some(0), None, None], &[false], &[3, 2, 1], None);
    assert_eq!(
        e,
        [
            Entry::Head(0),
            Entry::Row { win: 0, grouped: true },
            Entry::Pane { win: 0, idx: 0, grouped: true },
            Entry::Pane { win: 0, idx: 1, grouped: true },
            Entry::Pane { win: 0, idx: 2, grouped: true },
            Entry::Row { win: 1, grouped: false },
            Entry::Pane { win: 1, idx: 0, grouped: false },
            Entry::Pane { win: 1, idx: 1, grouped: false },
            Entry::Row { win: 2, grouped: false },
        ]
    );
    assert_eq!(entries(&[Some(0), None], &[true], &[4, 1], None), [Entry::Head(0), Entry::Row { win: 1, grouped: false }]);
    assert_eq!(
        entries(&[Some(0), Some(0), None], &[true], &[2, 1, 1], Some(0)),
        [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Pane { win: 0, idx: 0, grouped: true }, Entry::Pane { win: 0, idx: 1, grouped: true }, Entry::Row { win: 2, grouped: false }]
    );
}

#[test]
fn pane_rows_are_indented_and_spaced_like_the_reference_and_found_where_drawn() {
    let e = entries(&[Some(0), None], &[false], &[2, 2], None);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (win, p0, p1, free, q0) = (lay.rect(1), lay.rect(2), lay.rect(3), lay.rect(4), lay.rect(5));
    assert_eq!((p0.3, p1.3), (PANE_H, PANE_H));
    assert_eq!(p0.1, win.1 + ROW_H + GAP);
    assert_eq!(p1.1, p0.1 + PANE_H + GAP);
    assert_eq!(p0.0, PAD + PANE_IND_GROUPED);
    assert_eq!(p0.0 - win.0, 16);
    assert_eq!(q0.0, PAD + PANE_IND);
    assert_eq!(free.1, p1.1 + PANE_H + GAP);
    assert_eq!(lay.hit((p0.0 + 30) as f32, (p0.1 + 5) as f32), Some(Part::Pane(0, 0)));
    assert_eq!(lay.hit((p1.0 + 30) as f32, (p1.1 + 5) as f32), Some(Part::Pane(0, 1)));
    let c = pane_close_box(q0);
    assert_eq!(lay.hit((c.0 + 3) as f32, (c.1 + 3) as f32), Some(Part::ClosePane(1, 0)));
    assert_eq!(lay.hit((free.0 + 30) as f32, (free.1 + 5) as f32), Some(Part::Row(1)));
}

#[test]
fn a_groups_header_windows_and_the_windows_in_none_are_spaced_like_the_reference() {
    let wg = [Some(0), Some(0), None];
    let e = entries(&wg, &[false], &[1, 1, 1], None);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (head, a, b, free) = (lay.rect(0), lay.rect(1), lay.rect(2), lay.rect(3));
    assert_eq!(head.1, 42 + HEAD_H + SLOT_PAD + GROUP_GAP);
    assert_eq!((head.1 - 42, a.1 - 42), (92 - 40, 119 - 40));
    assert_eq!((head.3, a.3), (GROUP_H, ROW_H));
    assert_eq!(a.1, head.1 + GROUP_H + GAP);
    assert_eq!(b.1, a.1 + ROW_H + GAP);
    assert_eq!(free.1, b.1 + ROW_H + GAP, "a window in none follows the group with the gap between rows");
    let none = rows(1);
    let bare = Layout::Side { x0: 0, y0: 42, w: 220, entries: &none };
    assert_eq!(bare.rect(0).1, 42 + 38 + 4);
    assert_eq!(bare.new_box().1, 42 + 10);
    assert_eq!(bare.group_box().map(|g| (g.1, g.3)), Some((42 + 10, 24)));
    assert_eq!((a.0 - head.0, a.2 - head.2), (INDENT, -INDENT));
    assert_eq!(free.0, head.0);
    assert_eq!(lay.hit((head.0 + 30) as f32, (head.1 + 5) as f32), Some(Part::Head(0)));
    assert_eq!(lay.hit((a.0 + 30) as f32, (a.1 + 5) as f32), Some(Part::Row(0)));
}

fn group(name: &str, count: usize) -> GroupItem {
    let label_w = label_w(name.chars().count() as i32 * 8, digits(count) * 8);
    GroupItem { id: 0, name: name.into(), color: 1, collapsed: false, count, busy: false, label_w }
}

#[test]
fn tabs_share_the_bar_and_shrink_down_to_a_least_width() {
    let e = rows(3);
    let wide = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &[], first: 0 };
    assert_eq!(wide.rect(0).2, TAB_W);
    let (a, b) = (wide.rect(0), wide.rect(1));
    assert_eq!(b.0, a.0 + a.2 + TAB_GAP);
    let plus = wide.new_box();
    assert_eq!(plus.0, wide.rect(2).0 + wide.rect(2).2 + TAB_GAP);
    assert!(plus.0 + plus.2 <= 900);
    let e8 = rows(8);
    let tight = Layout::Top { x0: 118, x1: 700, entries: &e8, groups: &[], first: 0 };
    assert!(tight.rect(0).2 < TAB_W && tight.rect(0).2 >= TAB_MIN);
    assert!(a.1 >= 0 && a.1 + a.3 < TITLE_H as i32);
    assert_eq!(wide.hit((a.0 + 20) as f32, (a.1 + 10) as f32), Some(Part::Row(0)));
    assert_eq!(wide.hit((a.0 + 20) as f32, 1.0), None);
}

#[test]
fn tabs_past_the_bar_scroll_into_reach_a_tab_at_a_time() {
    let e = rows(9);
    let at = |first| Layout::Top { x0: 76, x1: 824, entries: &e, groups: &[], first };
    let click = |lay: Layout, k: usize| {
        let r = lay.rect(k);
        lay.hit((r.0 + 10) as f32, (r.1 + 10) as f32)
    };
    let lay = at(0);
    assert_eq!(lay.rect(0).0, 76);
    assert_eq!((click(lay, 6), click(lay, 7), lay.shown(lay.rect(8))), (Some(Part::Row(6)), None, false), "the last two are out of reach");
    let first = lay.scroll(1);
    assert_eq!(first, 1);
    let lay = at(first);
    assert_eq!(lay.rect(0), (0, 0, 0, 0));
    assert_eq!((lay.rect(1).0, lay.rect(1).2), (76, lay.rect(2).2), "the widths do not change with the scroll");
    assert_eq!((click(lay, 7), click(lay, 8)), (Some(Part::Row(7)), None));
    assert_eq!(lay.hit((lay.rect(0).0 + 10) as f32, 10.0), None, "nothing is left where it was");
    let end = lay.scroll(50);
    assert_eq!(end, 2);
    assert_eq!(click(at(end), 8), Some(Part::Row(8)));
    assert_eq!((at(end).scroll(1), at(end).scroll(-1), at(0).scroll(-3)), (2, 1, 0));
    assert_eq!(lay.new_box().0, 824 - TAB_NEW);
    let few = rows(2);
    let one = Layout::Top { x0: 76, x1: 824, entries: &few, groups: &[], first: 1 };
    assert_eq!(one.new_box().0, one.rect(1).0 + one.rect(1).2 + TAB_GAP);
    assert_eq!((at(0).reveal(3), at(0).reveal(8), at(2).reveal(8), at(2).reveal(0), at(2).reveal(5)), (0, 2, 2, 0, 2));
    assert_eq!(at(99).reveal(4), 4);
}

#[test]
fn the_tabs_scroll_a_group_with_its_windows_at_a_time() {
    let wg = [Some(0), Some(0), Some(0), None, None, None, None, None, None];
    let e = entries(&wg, &[false], &[1; 9], None);
    let g = [group("docs", 3)];
    let at = |first| Layout::Top { x0: 76, x1: 700, entries: &e, groups: &g, first };
    assert_eq!(e[0], Entry::Head(0));
    assert_eq!(at(0).scroll(1), 4);
    assert_eq!(unit_start(&e, 2), 0);
    assert_eq!(unit_next(&e, 2), 4);
    assert_eq!(at(2).scroll(-1), 0, "back from inside the group is its start");
    assert_eq!(at(5).scroll(-1), 4);
    assert_eq!(at(4).scroll(-1), 0);
    let lay = at(4);
    assert_eq!((lay.rect(0), lay.rect(1), lay.rect(3)), ((0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0)));
    assert_eq!(lay.rect(4).0, 76);
    assert!(lay.hit(80.0, 10.0).is_some());
    let mut containers = 0;
    lay.containers(&mut |_, _| containers += 1);
    assert_eq!(containers, 0);
    let mut containers = 0;
    at(0).containers(&mut |_, _| containers += 1);
    assert_eq!(containers, 1);
    assert_eq!(at(5).reveal(2), 0);
}

#[test]
fn the_rename_field_sits_where_the_title_was_and_stops_before_the_cross() {
    let e = entries(&[Some(0), None], &[false], &[1, 1], None);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (row, f) = (lay.rect(2), lay.edit_rect(1).unwrap());
    assert_eq!((f.0 - row.0, f.3), (9 + 13 + 7, 22), "after the icon, 22 px tall as the reference's input");
    assert_eq!(f.1 - row.1, (ROW_H - 22) / 2, "centred in the row");
    assert!(f.0 + f.2 <= close_box(row).0, "it ends before the cross");
    assert_eq!(f.2, 220 - 2 * PAD - 29 - 30, "the reference's flex: 1 between the icon and the cross");
    let folded = entries(&[Some(0), None], &[true], &[1, 1], None);
    assert!(Layout::Side { x0: 0, y0: 42, w: 220, entries: &folded }.edit_rect(0).is_none());
    let tabs = rows(2);
    let top = Layout::Top { x0: 118, x1: 900, entries: &tabs, groups: &[], first: 0 };
    assert!(top.edit_rect(1).is_some() && top.edit_rect(2).is_none());
    let t = top.rect(1);
    assert_eq!(top.edit_rect(1).unwrap().0, t.0 + 29);
}

#[test]
fn the_rename_text_scrolls_just_far_enough_to_keep_the_caret_in_view() {
    let w8 = |a: usize, z: usize| (z - a) as i32 * 8;
    assert_eq!(edit_first(0, 111, w8), 0);
    assert_eq!(edit_first(13, 111, w8), 0, "thirteen characters fit with the caret after them: no scroll yet");
    assert_eq!(edit_first(14, 111, w8), 1, "one more: scrolled by one");
    assert_eq!(edit_first(20, 111, w8), 7);
    for caret in 0..60 {
        let first = edit_first(caret, 111, w8);
        assert!(caret >= first && w8(first, caret) <= 111, "{caret}");
        assert!(first == 0 || w8(first - 1, caret) > 111, "{caret}: scrolled too far");
    }
    let w = |a: usize, z: usize| (a..z).map(|i| if i % 2 == 0 { 12 } else { 4 }).sum::<i32>();
    assert_eq!(edit_first(10, 40, w), 5);
    assert_eq!(edit_first(3, 0, w), 3, "a field with no room shows from the caret");
}

#[test]
fn a_folded_group_at_the_top_shows_only_the_window_on_screen_if_it_is_its_own() {
    let wg = [Some(0), Some(0), Some(1), None];
    let open = top_entries(&wg, &[false, true], 3);
    assert_eq!(open, [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 1, grouped: true }, Entry::Head(1), Entry::Row { win: 3, grouped: false }]);
    let wg = [Some(0), Some(0), None];
    assert_eq!(top_entries(&wg, &[true], 1), [Entry::Head(0), Entry::Row { win: 1, grouped: true }, Entry::Row { win: 2, grouped: false }]);
    assert_eq!(top_entries(&wg, &[true], 2), [Entry::Head(0), Entry::Row { win: 2, grouped: false }]);
    assert_eq!(top_entries(&[None, None], &[], 0), rows(2));
}

#[test]
fn a_group_at_the_top_is_a_container_with_a_chip_and_its_tabs_like_the_reference() {
    let wg = [Some(0), Some(0), None];
    let e = top_entries(&wg, &[false], 0);
    let groups = [group("arcton", 3)];
    let lay = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &groups, first: 0 };
    let (chip, a, b, loose) = (lay.rect(0), lay.rect(1), lay.rect(2), lay.rect(3));
    assert_eq!((chip.2, chip.3), (CHIP_FIXED + 7 * 8, CHIP_H));
    let mut boxes = Vec::new();
    lay.containers(&mut |g, r| boxes.push((g, r)));
    let (g, c) = boxes[0];
    assert_eq!(g, 0);
    assert_eq!((c.0 + GROUP_PAD, c.1 + GROUP_PAD, c.3), (chip.0, a.1, TAB_H + 2 * GROUP_PAD));
    assert_eq!(a.0, chip.0 + chip.2 + GROUP_INNER);
    assert_eq!(b.0, a.0 + a.2 + GROUP_INNER);
    assert_eq!(c.0 + c.2, b.0 + b.2 + GROUP_PAD);
    assert_eq!(chip.1 + chip.3 / 2, a.1 + a.3 / 2);
    assert_eq!(loose.0, c.0 + c.2 + TAB_GAP);
    assert_eq!(lay.hit((chip.0 + 20) as f32, (chip.1 + 5) as f32), Some(Part::Head(0)));
    assert_eq!(lay.hit((a.0 + 20) as f32, (a.1 + 5) as f32), Some(Part::Row(0)));
    assert_eq!(lay.hit((b.0 + 20) as f32, (b.1 + 5) as f32), Some(Part::Row(1)));
    assert_eq!(lay.hit((loose.0 + 20) as f32, (loose.1 + 5) as f32), Some(Part::Row(2)));
    assert_eq!(lay.hit((c.0 + 1) as f32, (c.1 + 1) as f32), None);
    assert_eq!(lay.new_box().0, loose.0 + loose.2 + TAB_GAP);
}

#[test]
fn the_tabs_make_room_for_the_chips_and_the_containers() {
    let wg = [Some(0), Some(0), Some(1), None];
    let e = top_entries(&wg, &[false, false], 0);
    let groups = [group("arcton", 3), group("docs", 1)];
    for x1 in [500, 700, 900, 1400] {
        let lay = Layout::Top { x0: 118, x1, entries: &e, groups: &groups, first: 0 };
        let plus = lay.new_box();
        let last = lay.rect(e.len() - 1);
        assert!(plus.0 + plus.2 <= x1, "{x1}: the + fits");
        if last.0 + last.2 + TAB_GAP <= plus.0 {
            assert_eq!(plus.0, last.0 + last.2 + TAB_GAP, "{x1}");
        }
        let w = lay.rect(1).2;
        assert!((TAB_MIN..=TAB_W).contains(&w), "{x1}");
        assert_eq!([lay.rect(2).2, lay.rect(4).2, lay.rect(5).2], [w; 3], "{x1}");
    }
    let narrow = Layout::Top { x0: 118, x1: 500, entries: &e, groups: &groups, first: 0 };
    let roomy = Layout::Top { x0: 118, x1: 1400, entries: &e, groups: &groups, first: 0 };
    assert!(narrow.rect(1).2 < roomy.rect(1).2);
    assert_eq!(roomy.rect(1).2, TAB_W);
}

#[test]
fn what_does_not_fit_the_bar_is_left_out_and_the_plus_stays_in_reach() {
    let e = rows(20);
    let lay = Layout::Top { x0: 118, x1: 600, entries: &e, groups: &[], first: 0 };
    let plus = lay.new_box();
    assert_eq!(plus.0 + plus.2, 600, "the + is pinned to the end of the bar");
    let seen = (0..e.len()).filter(|&k| lay.shown(lay.rect(k))).count();
    assert!(seen > 0 && seen < 20);
    let off = lay.rect(19);
    assert_eq!(lay.hit((off.0 + 10) as f32, (off.1 + 5) as f32), None);
    assert_eq!(lay.hit((plus.0 + 5) as f32, (plus.1 + 5) as f32), Some(Part::New));
    let last = lay.rect(seen - 1);
    assert!(last.0 + last.2 + TAB_GAP <= plus.0);
}

#[test]
fn long_names_make_the_chip_at_most_180_px() {
    let long = group("a very very long group name indeed", 12);
    assert_eq!(chip_w(&long), CHIP_MAX, "a long name takes all a chip has room for, and no more");
    assert_eq!(chip_w(&group("x", 1)), CHIP_FIXED + 2 * 8);
    assert_eq!(label_w(50, CHIP_MAX), CHIP_MAX);
}

#[test]
fn a_status_is_the_busiest_of_the_panes() {
    use Status::*;
    assert_eq!(Status::of([]), Idle);
    assert_eq!(Status::of([Idle, Idle]), Idle);
    assert_eq!(Status::of([Idle, Failed]), Failed);
    assert_eq!(Status::of([Failed, Running, Idle]), Running, "a command running says more than a failed one");
    assert_eq!(Status::of([Running]), Running);
    let (waits, works) = (Agent(crate::base::agent::Agent::Claude, State::Waiting), Agent(crate::base::agent::Agent::Claude, State::Working));
    assert_eq!(Status::of([Failed, works, Idle]), works, "an agent says more than a failure");
    assert_eq!(Status::of([works, Running]), Running, "a command running says more than an agent at work");
    assert_eq!(Status::of([Running, waits, works]), waits, "an agent waiting for the user says the most");
    let other = Agent(crate::base::agent::Agent::Codex, State::Unknown);
    assert_eq!(Status::of([other, works]), other, "the first of equals");
}

#[test]
fn the_spinner_turns_once_in_800_ms() {
    assert_eq!(spin_phase(0), 0.0);
    assert_eq!(spin_phase(400), 0.5);
    assert_eq!(spin_phase(800), 0.0);
    assert!((spin_phase(1_000_200) - 0.25).abs() < 1e-6);
}

fn panel() -> Vec<Entry> {
    entries(&[Some(0), Some(0), Some(1), None, None], &[false, true], &[1, 2, 1, 1, 1], None)
}

#[test]
fn a_window_over_a_row_goes_before_or_after_it_by_the_half_the_pointer_is_in() {
    let e = panel();
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let r3 = lay.rect(6);
    let (x, up) = ((r3.0 + 20) as f32, (r3.1 + 3) as f32);
    assert_eq!(lay.target(Grab::Win(4), x, up), Some(Target::Near { win: 3, after: false }));
    assert_eq!(lay.target(Grab::Win(4), x, (r3.1 + r3.3 - 3) as f32), Some(Target::Near { win: 3, after: true }));
    assert_eq!(lay.target(Grab::Win(3), x, up), None);
    let (row1, p0, p1) = (lay.rect(2), lay.rect(3), lay.rect(4));
    assert_eq!(lay.target(Grab::Win(4), x, (p0.1 + 2) as f32), Some(Target::Near { win: 1, after: false }));
    assert_eq!(lay.target(Grab::Win(4), x, (p1.1 + p1.3 - 2) as f32), Some(Target::Near { win: 1, after: true }));
    assert_eq!(lay.target(Grab::Win(4), x, (row1.1 + 2) as f32), Some(Target::Near { win: 1, after: false }));
    let gap = (r3.1 + r3.3) as f32;
    assert_eq!(lay.target(Grab::Win(0), x, gap + 0.5), Some(Target::Near { win: 4, after: false }));
}

#[test]
fn a_window_over_a_header_goes_into_the_group_and_on_the_empty_part_out_of_all() {
    let e = panel();
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (h0, h1) = (lay.rect(0), lay.rect(5));
    assert_eq!(lay.target(Grab::Win(3), (h0.0 + 30) as f32, (h0.1 + 5) as f32), Some(Target::Into(0)));
    assert_eq!(lay.target(Grab::Win(3), (h1.0 + 30) as f32, (h1.1 + 5) as f32), Some(Target::Into(1)));
    let last = lay.rect(7);
    assert_eq!(lay.target(Grab::Win(0), 30.0, (last.1 + last.3 + 40) as f32), Some(Target::End));
    assert_eq!(lay.target(Grab::Win(0), 300.0, (h0.1 + 5) as f32), None);
    assert_eq!(lay.target(Grab::Win(0), 30.0, 50.0), None);
    assert_eq!(lay.target(Grab::Group(0), 30.0, (last.1 + last.3 + 40) as f32), None);
}

#[test]
fn a_group_over_another_goes_before_or_after_it_and_over_a_loose_window_after_the_last() {
    let e = panel();
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (h0, row0, h1, loose) = (lay.rect(0), lay.rect(1), lay.rect(5), lay.rect(6));
    let x = (h1.0 + 30) as f32;
    assert_eq!(lay.target(Grab::Group(0), x, (h1.1 + 2) as f32), Some(Target::Beside { group: 1, after: false }));
    assert_eq!(lay.target(Grab::Group(0), x, (h1.1 + h1.3 - 2) as f32), Some(Target::Beside { group: 1, after: true }));
    assert_eq!(lay.target(Grab::Group(1), (row0.0 + 30) as f32, (row0.1 + 2) as f32), Some(Target::Beside { group: 0, after: false }));
    assert_eq!(lay.target(Grab::Group(1), (row0.0 + 30) as f32, (row0.1 + row0.3 - 2) as f32), Some(Target::Beside { group: 0, after: true }));
    assert_eq!(lay.target(Grab::Group(0), (h0.0 + 30) as f32, (h0.1 + 5) as f32), None);
    assert_eq!(lay.target(Grab::Group(0), (loose.0 + 30) as f32, (loose.1 + 5) as f32), Some(Target::Beside { group: 1, after: true }));
    assert_eq!(lay.target(Grab::Group(1), (loose.0 + 30) as f32, (loose.1 + 5) as f32), None);
}

#[test]
fn at_the_top_a_window_goes_by_the_half_of_the_tab_and_into_a_chip() {
    let wg = [Some(0), Some(0), None, None];
    let e = top_entries(&wg, &[false], 0);
    let groups = [group("arcton", 2)];
    let lay = Layout::Top { x0: 118, x1: 900, entries: &e, groups: &groups, first: 0 };
    let (chip, a, loose) = (lay.rect(0), lay.rect(1), lay.rect(4));
    let y = (a.1 + 10) as f32;
    assert_eq!(lay.target(Grab::Win(3), (chip.0 + 10) as f32, y), Some(Target::Into(0)));
    assert_eq!(lay.target(Grab::Win(3), (a.0 + 10) as f32, y), Some(Target::Near { win: 0, after: false }));
    assert_eq!(lay.target(Grab::Win(3), (a.0 + a.2 - 10) as f32, y), Some(Target::Near { win: 0, after: true }));
    assert_eq!(lay.target(Grab::Win(0), (a.0 + 10) as f32, y), None, "over itself");
    assert_eq!(lay.target(Grab::Win(0), (loose.0 + 10) as f32, y), Some(Target::Near { win: 3, after: false }));
    let plus = lay.new_box();
    assert_eq!(lay.target(Grab::Win(0), (plus.0 + 5) as f32, y), Some(Target::End));
    assert_eq!(lay.target(Grab::Win(0), 890.0, y), Some(Target::End));
    assert_eq!(lay.target(Grab::Group(0), (loose.0 + 10) as f32, y), None);
    assert_eq!(lay.target(Grab::Win(3), (a.0 + 10) as f32, 60.0), None, "below the bar");
    assert_eq!(lay.target(Grab::Win(3), 50.0, y), None, "left of the tabs");
    assert_eq!(lay.target(Grab::Win(3), 920.0, y), None, "past the bar");
}

#[test]
fn marks_sit_on_the_edge_the_drop_would_use() {
    let e = panel();
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let (row, loose, h1) = (lay.rect(6), lay.rect(7), lay.rect(5));
    assert_eq!(lay.mark(Target::Near { win: 3, after: false }), Some(Mark::Line((row.0, row.1 - MARK, row.2, MARK))));
    assert_eq!(lay.mark(Target::Near { win: 3, after: true }), Some(Mark::Line((row.0, row.1 + row.3, row.2, MARK))));
    let (w1, p1) = (lay.rect(2), lay.rect(4));
    assert_eq!(lay.mark(Target::Near { win: 1, after: true }), Some(Mark::Line((w1.0, p1.1 + p1.3, w1.2, MARK))));
    assert_eq!(lay.mark(Target::Into(1)), Some(Mark::Ring(h1, 1)));
    let h0 = lay.rect(0);
    assert_eq!(lay.mark(Target::Beside { group: 0, after: false }), Some(Mark::Line((h0.0, h0.1 - MARK, h0.2, MARK))));
    assert_eq!(lay.mark(Target::Beside { group: 0, after: true }), Some(Mark::Line((h0.0, p1.1 + p1.3, h0.2, MARK))));
    let Some(Mark::Line((_, y, _, _))) = lay.mark(Target::End) else { panic!() };
    assert!(y > loose.1 + loose.3);
    let wg = [Some(0), None];
    let te = top_entries(&wg, &[false], 0);
    let groups = [group("g", 1)];
    let top = Layout::Top { x0: 118, x1: 900, entries: &te, groups: &groups, first: 0 };
    let (chip, tab, free) = (top.rect(0), top.rect(1), top.rect(2));
    assert_eq!(top.mark(Target::Near { win: 1, after: false }), Some(Mark::Line((free.0 - MARK, free.1, MARK, free.3))));
    assert_eq!(top.mark(Target::Near { win: 0, after: true }), Some(Mark::Line((tab.0 + tab.2, tab.1, MARK, tab.3))));
    assert_eq!(top.mark(Target::Into(0)), Some(Mark::Ring(chip, 0)));
    let mut c = (0, (0, 0, 0, 0));
    top.containers(&mut |g, r| c = (g, r));
    assert_eq!(top.mark(Target::Beside { group: 0, after: false }), Some(Mark::Line((c.1.0 - MARK, c.1.1, MARK, c.1.3))));
    assert_eq!(top.mark(Target::Near { win: 9, after: true }), None);
}

#[test]
fn a_drag_from_a_press_to_a_drop_does_what_its_mark_promised() {
    let wg = [Some(0), Some(0), None, None];
    let e = entries(&wg, &[false], &[1; 4], None);
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    let head = lay.rect(0);
    let to = lay.target(Grab::Win(3), (head.0 + 30) as f32, (head.1 + 5) as f32).unwrap();
    assert_eq!(lay.mark(to), Some(Mark::Ring(head, 0)));
    let a = crate::workspace::dnd::arrange(&wg, 1, Grab::Win(3), to).unwrap();
    assert_eq!((a.order.as_slice(), a.group.as_slice()), (&[3, 0, 1, 2][..], &[Some(0), Some(0), Some(0), None][..]));
    let wg2 = a.group;
    let e2 = entries(&wg2, &[false], &[1; 4], None);
    assert_eq!(e2, [Entry::Head(0), Entry::Row { win: 0, grouped: true }, Entry::Row { win: 1, grouped: true }, Entry::Row { win: 2, grouped: true }, Entry::Row { win: 3, grouped: false }]);

    let te = top_entries(&wg, &[false], 0);
    let groups = [group("g", 2)];
    let top = Layout::Top { x0: 118, x1: 900, entries: &te, groups: &groups, first: 0 };
    let tab = top.rect(2);
    let to = top.target(Grab::Win(3), (tab.0 + 5) as f32, (tab.1 + 5) as f32).unwrap();
    assert_eq!(to, Target::Near { win: 1, after: false });
    assert_eq!(top.mark(to), Some(Mark::Line((tab.0 - MARK, tab.1, MARK, tab.3))));
    let a = crate::workspace::dnd::arrange(&wg, 1, Grab::Win(3), to).unwrap();
    assert_eq!((a.order.as_slice(), a.group.as_slice()), (&[0, 3, 1, 2][..], &[Some(0), Some(0), Some(0), None][..]));
}

#[test]
fn the_ghost_follows_the_pointer_inside_the_list() {
    let region = (10, 40, 200, 300);
    assert_eq!(ghost_at(region, (100, 30), (100.0, 100.0), (20.0, 5.0)), (80, 95));
    assert_eq!(ghost_at(region, (100, 30), (0.0, 0.0), (20.0, 5.0)), (10, 40));
    assert_eq!(ghost_at(region, (100, 30), (500.0, 900.0), (20.0, 5.0)), (110, 310));
    assert_eq!(ghost_at((10, 40, 100, 30), (100, 30), (50.0, 90.0), (0.0, 0.0)), (10, 40));
}

#[test]
fn what_is_grabbed_is_found_by_its_box() {
    let e = panel();
    let lay = Layout::Side { x0: 0, y0: 42, w: 220, entries: &e };
    assert_eq!(lay.grab_box(Grab::Win(3)), Some(lay.rect(6)));
    assert_eq!(lay.grab_box(Grab::Group(1)), Some(lay.rect(5)));
    assert_eq!(lay.grab_box(Grab::Win(2)), None);
    assert_eq!(lay.grab_box(Grab::Group(7)), None);
}

#[test]
fn counts_are_written_without_a_string() {
    for n in [0, 1, 9, 10, 99, 100, 12345, usize::MAX] {
        assert_eq!(dec(n, &mut [0; 20]), n.to_string());
        assert_eq!(digits(n), n.to_string().len() as i32);
    }
}

#[test]
fn the_items_are_read_back_as_they_were_pushed() {
    let mut it = Items::default();
    for round in 0..2 {
        it.clear();
        it.push_win("one", true, false, 2, Status::Running);
        it.push_pane(true, Status::Running, |t| t.push_str("Pane 1"));
        it.push_pane(false, Status::Idle, |t| t.push_str("Pane 2 \u{b7} vim"));
        it.push_win("two", false, true, 0, Status::Idle);
        it.push_win("three", false, false, 3, Status::Failed);
        it.push_pane(false, Status::Failed, |t| t.push_str("Pane 1"));
        assert_eq!(it.len(), 3, "round {round}");
        let one = it.win(0);
        assert_eq!((one.title, one.selected, one.unread, one.badge, one.status), ("one", true, false, 2, Status::Running));
        assert_eq!((it.pane(0, 1).title, it.pane(0, 1).active, it.pane(0, 1).status), ("Pane 2 \u{b7} vim", false, Status::Idle));
        assert_eq!(it.win(1).title, "two");
        assert_eq!((it.pane(2, 0).title, it.pane(2, 0).status), ("Pane 1", Status::Failed), "a pane belongs to the window before it");
    }
}
