use super::*;
use crate::{ui::overlay::NoGrid, platform::Mods};

const G: Geo = Geo { w: 900, h: 620, square: false };
const AREA: Rect = (220, 42, 680, 550);

fn card(id: u32, title: &str, group: Option<u8>) -> Card {
    Card { id, group, title: title.into(), meta: "~/lab/axon".into(), panes: 1, ..Card::default() }
}

fn sample() -> Overview {
    let cards = vec![card(1, "arcton", Some(0)), card(2, "servidor", Some(0)), card(3, "pruebas", Some(0)), card(4, "notas", Some(1)), Card { current: true, ..card(5, "~", None) }];
    let groups = vec![Group { name: "arcton".into(), color: 1 }, Group { name: "docs".into(), color: 3 }];
    Overview::new(cards, groups, AREA)
}

fn key(sym: u32) -> Key {
    Key { sym, ..Key::default() }
}

fn typed(s: &str) -> Key {
    Key { sym: s.chars().next().unwrap() as u32, text: s.into(), ..Key::default() }
}

fn alt(c: char) -> Key {
    Key { sym: c as u32, mods: Mods { alt: true, ..Mods::default() }, ..Key::default() }
}

#[test]
fn columns_follow_the_reference_auto_fill_of_210_px_with_12_between() {
    assert_eq!(columns(827), 3);
    assert_eq!(column_width(827, 3), 267);
    assert_eq!(columns(607), 2);
    assert_eq!(column_width(607, 2), 297);
    assert_eq!(columns(100), 1);
    assert_eq!(columns(431), 1);
    assert_eq!(columns(432), 2);
    assert_eq!(columns(653), 2);
    assert_eq!(columns(654), 3);
    for w in 210..2000 {
        let c = columns(w);
        assert!(c == 1 || column_width(w, c) >= MIN_COL, "{w}");
        assert!(c * column_width(w, c) + (c - 1) * GAP <= w.max(MIN_COL));
    }
    assert_eq!(grid_width(899), 899 - 40 - 2 - 20);
}

#[test]
fn a_card_is_178_px_high_and_a_row_of_cards_makes_the_reference_section() {
    assert_eq!(CARD_H, 178);
    assert_eq!(HEAD_H, 57, "14 + 30 + 12 + the hairline");
    let mut heights = Vec::new();
    let o = Overview::new(vec![card(1, "a", Some(0)), card(2, "b", Some(0)), card(3, "c", Some(0))], vec![Group { name: "g".into(), color: 1 }], (0, 42, 900, 550));
    o.layout(|it| {
        if let Item::Sec(s, r) = it
            && s.group.is_some()
        {
            heights.push(r.3);
        }
    });
    assert_eq!(heights, [236], "three cards in the three columns of a wide body");
    let narrow = Overview { area: (0, 42, 600, 550), ..o };
    narrow.layout(|it| {
        if let Item::Sec(s, r) = it
            && s.group.is_some()
        {
            heights = vec![r.3];
        }
    });
    assert_eq!(heights, [236 + 178 + 12], "the third card goes to a second row");
}

#[test]
fn cards_sit_in_their_sections_in_a_grid_and_the_tile_ends_the_list() {
    let o = sample();
    let (mut secs, mut cards, mut tile) = (Vec::new(), Vec::new(), None);
    let total = o.layout(|it| match it {
        Item::Sec(s, r) => secs.push((s.group, r)),
        Item::Card(ci, r) => cards.push((o.cards[ci].id, r)),
        Item::Tile(r) => tile = Some(r),
        Item::Empty(_) => panic!("a window is in none"),
        Item::Nothing(_) => panic!("there are windows"),
    });
    assert_eq!(secs.iter().map(|s| s.0).collect::<Vec<_>>(), [Some(0), Some(1), None]);
    assert_eq!(cards.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    assert_eq!(cards[0].1.1, cards[1].1.1);
    assert_eq!(cards[2].1.1, cards[0].1.1 + CARD_H + GAP);
    assert_eq!(cards[2].1.0, cards[0].1.0);
    assert_eq!(cards[1].1.0, cards[0].1.0 + cards[0].1.2 + GAP);
    assert_eq!(secs[1].1.1, secs[0].1.1 + secs[0].1.3 + SEC_GAP);
    let tile = tile.unwrap();
    assert_eq!(tile.1, secs[2].1.1 + secs[2].1.3 + SEC_GAP);
    assert_eq!(total, tile.1 + TILE_H + BODY_BOTTOM);
    assert_eq!(cards[0].1.0, secs[0].1.0 + 1 + SEC_PAD);
    assert!(cards[2].1.1 + CARD_H < secs[0].1.1 + secs[0].1.3 - 12);
}

#[test]
fn the_filter_narrows_the_cards_by_name_directory_group_and_terminal_text() {
    let mut o = sample();
    o.cards[1].meta = "~/servicios · main".into();
    let shown = |o: &Overview| o.order().iter().map(|&i| o.cards[i].id).collect::<Vec<_>>();
    assert_eq!(shown(&o), [1, 2, 3, 4, 5]);
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    for c in "SERV".chars() {
        assert_eq!(o.key(&typed(&c.to_string()), &cx), Out::Redraw);
    }
    assert_eq!(shown(&o), [2], "the name and the directory, case ignored");
    o.field.set("");
    o.lower = "docs".into();
    assert_eq!(shown(&o), [4], "the group's name");
    o.lower = "hmr".into();
    assert!(shown(&o).is_empty());
    o.cards[2].text_hit = true;
    assert_eq!(shown(&o), [3], "the app found it in the terminal's text");
    o.cards[2].text_hit = false;
    let mut seen = (0, 0, 0);
    o.layout(|it| match it {
        Item::Tile(_) => seen.0 += 1,
        Item::Nothing(_) => seen.1 += 1,
        Item::Sec(..) => seen.2 += 1,
        Item::Card(..) | Item::Empty(_) => {}
    });
    assert_eq!(seen, (0, 1, 0));
    o.lower.clear();
    let mut tile = 0;
    o.layout(|it| tile += matches!(it, Item::Tile(_)) as i32);
    assert_eq!(tile, 1);
}

#[test]
fn with_groups_and_no_loose_window_the_section_of_none_stays_and_says_it_is_empty() {
    let groups = vec![Group { name: "a".into(), color: 1 }, Group { name: "b".into(), color: 3 }];
    let mut o = Overview::new(vec![card(1, "x", Some(0)), card(2, "y", Some(1))], groups, AREA);
    let (mut secs, mut empty) = (Vec::new(), Vec::new());
    let total = o.layout(|it| match it {
        Item::Sec(s, r) => secs.push((s.group, r)),
        Item::Empty(r) => empty.push(r),
        _ => {}
    });
    assert_eq!(secs.iter().map(|s| s.0).collect::<Vec<_>>(), [Some(0), Some(1), None]);
    let (none, e) = (secs[2].1, empty[0]);
    assert_eq!(empty.len(), 1);
    assert_eq!(none.3, SEC_FIXED + EMPTY_H, "a head, the box with its margins and the padding");
    assert_eq!((e.0, e.1, e.2, e.3), (none.0 + 1 + SEC_PAD, none.1 + 1 + SEC_PAD + SEC_HEAD + SEC_HEAD_GAP + 6, none.2 - 2 - 2 * SEC_PAD, EMPTY_BOX));
    assert!(total > none.1 + none.3, "the tile follows it");
    o.lower = "x".into();
    let mut n = 0;
    o.layout(|it| n += matches!(it, Item::Empty(_)) as i32);
    assert_eq!(n, 0);
    let none_at_all = Overview::new(vec![], vec![], AREA);
    none_at_all.layout(|it| assert!(!matches!(it, Item::Empty(_))));
}

#[test]
fn contains_ci_ignores_case_and_accents_of_the_pattern_only_as_lowercase() {
    assert!(contains_ci("Servidor ARCTON", "arcton"));
    assert!(contains_ci("~/Lab/Árbol", "árbol"));
    assert!(contains_ci("anything", ""));
    assert!(!contains_ci("abc", "abd"));
    assert!(!contains_ci("", "a"));
    assert!(contains_ci("x [HMR] y", "[hmr]"));
}

#[test]
fn the_arrows_move_between_cards_by_rows_and_through_the_sections() {
    let c = [3, 1, 2];
    assert_eq!(step(&c, 2, 0, Dir::Right), 1);
    assert_eq!(step(&c, 2, 1, Dir::Right), 2, "reading order goes on to the next row");
    assert_eq!(step(&c, 2, 5, Dir::Right), 5, "and stops at the last card");
    assert_eq!(step(&c, 2, 0, Dir::Left), 0);
    assert_eq!(step(&c, 2, 0, Dir::Down), 2);
    assert_eq!(step(&c, 2, 1, Dir::Down), 2, "a shorter last row: the card that is there");
    assert_eq!(step(&c, 2, 2, Dir::Down), 3, "into the next section");
    assert_eq!(step(&c, 2, 3, Dir::Down), 4);
    assert_eq!(step(&c, 2, 5, Dir::Down), 5, "nothing below the last row");
    assert_eq!(step(&c, 2, 5, Dir::Up), 3, "up from the second column into a one-card section");
    assert_eq!(step(&c, 2, 3, Dir::Up), 2, "the last row of the section above, the same column or the last card");
    assert_eq!(step(&c, 2, 1, Dir::Up), 1, "nothing above the first row");
    assert_eq!(step(&c, 2, 4, Dir::Up), 3);
    assert_eq!((step(&c, 2, 3, Dir::First), step(&c, 2, 3, Dir::Last)), (0, 5));
    assert_eq!(step(&[2, 0, 2], 3, 1, Dir::Down), 3);
    assert_eq!(step(&[2, 0, 2], 3, 2, Dir::Up), 0);
    assert_eq!(step(&[4], 1, 1, Dir::Down), 2);
    assert_eq!(step(&[], 2, 0, Dir::Down), 0);
    assert_eq!(step(&[2], 2, 9, Dir::Left), 0, "a position past the end is clamped");
}

#[test]
fn arrow_keys_select_cards_scroll_them_into_view_and_enter_goes_to_the_selected_one() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = sample();
    assert_eq!(o.selected_id(), Some(5), "the window on screen is selected when it opens");
    assert_eq!(o.key(&key(sym::UP), &cx), Out::Redraw);
    assert_eq!(o.selected_id(), Some(4));
    o.key(&key(sym::UP), &cx);
    o.key(&key(sym::UP), &cx);
    assert_eq!(o.selected_id(), Some(1), "back to the first card");
    assert!(o.scroll <= 8, "the first row's section head is in view");
    assert_eq!(o.key(&key(sym::RETURN), &cx), Out::Run(Cmd::Go(1).encode()));
    o.key(&key(sym::END), &cx);
    assert_eq!(o.selected_id(), Some(1), "End is the filter's, without Ctrl");
    let ctrl_end = Key { sym: sym::END, mods: Mods { ctrl: true, ..Mods::default() }, ..Key::default() };
    o.key(&ctrl_end, &cx);
    assert_eq!(o.selected_id(), Some(5));
    assert!(o.scroll > 0, "the last card is below the fold of a 550 px workspace and was scrolled to");
    let card_bottom = {
        let mut b = 0;
        o.layout(|it| {
            if let Item::Card(ci, r) = it
                && o.cards[ci].id == 5
            {
                b = r.1 + r.3;
            }
        });
        b
    };
    assert!(card_bottom - o.scroll <= o.view_h(), "the selected card ends inside the viewport");
    o.key(&key(sym::LEFT), &cx);
    assert_eq!(o.selected_id(), Some(4));
    o.key(&typed("x"), &cx);
    o.key(&key(sym::LEFT), &cx);
    assert_eq!(o.field.caret(), 0);
    let mut o = sample();
    o.key(&key(sym::TAB), &cx);
    assert_eq!(o.selected_id(), Some(1), "after the last, the first");
    let back = Key { sym: sym::TAB, mods: Mods { shift: true, ..Mods::default() }, ..Key::default() };
    o.key(&back, &cx);
    assert_eq!(o.selected_id(), Some(5), "before the first, the last");
    o.key(&back, &cx);
    assert_eq!(o.selected_id(), Some(4));
}

#[test]
fn the_filter_keeps_the_selection_on_a_shown_card_and_enter_opens_the_first_when_it_is_gone() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = sample();
    for c in "pru".chars() {
        o.key(&typed(&c.to_string()), &cx);
    }
    assert_eq!(o.order().len(), 1);
    assert_eq!(o.selected_id(), None, "the selected window (5) is filtered out");
    assert_eq!(o.key(&key(sym::RETURN), &cx), Out::Run(Cmd::Go(3).encode()), "Enter takes the first shown");
    for c in "zz".chars() {
        o.key(&typed(&c.to_string()), &cx);
    }
    assert_eq!(o.key(&key(sym::RETURN), &cx), Out::None);
    assert_eq!(o.key(&key(sym::DOWN), &cx), Out::None);
}

#[test]
fn escape_clears_the_filter_first_and_closes_after_that() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = sample();
    assert!(!o.handles_escape(), "nothing typed: the stack closes it");
    o.key(&typed("a"), &cx);
    assert!(o.handles_escape(), "the filter has text: Esc is the filter's");
    o.field.set("");
    o.lower.clear();
    assert!(!o.handles_escape());
    assert_eq!(o.key(&alt('o'), &cx), Out::Close);
    assert_eq!(o.key(&alt('n'), &cx), Out::Act(Cmd::NewWindow.encode()));
    assert_eq!(o.key(&alt('2'), &cx), Out::Run(Cmd::Go(2).encode()));
    assert_eq!(o.key(&alt('9'), &cx), Out::None, "there is no ninth window");
    assert_eq!(o.key(&alt('z'), &cx), Out::None, "other chords are swallowed");
}

#[test]
fn commands_survive_the_trip_through_a_u32() {
    for c in [Cmd::Go(7), Cmd::Go(MASK - 1), Cmd::Close(0), Cmd::NewWindow, Cmd::NewGroup(None), Cmd::NewGroup(Some(3)), Cmd::AddTo(5), Cmd::EditGroup(2)] {
        assert_eq!(Cmd::decode(c.encode()), Some(c), "{c:?}");
    }
    assert_eq!(Cmd::decode(0), None);
    assert_eq!(Cmd::decode(9 << 24), None);
}

#[test]
fn the_header_drops_what_does_not_fit_and_keeps_the_filter_and_the_cross() {
    let (tw, cw, gw, ww) = (68, 120, 76, 88);
    let wide = head((0, 42, 900, 550), tw, cw, gw, ww);
    assert!(wide.count.is_some() && wide.labels && wide.group.is_some() && wide.window.is_some());
    assert_eq!(wide.search.2, SEARCH_W);
    assert_eq!(wide.close.0 + wide.close.2, 900 - PAD_X);
    let (g, w) = (wide.group.unwrap(), wide.window.unwrap());
    assert_eq!(w.0 + w.2 + HEAD_GAP, wide.close.0, "10 px between the buttons and the cross");
    assert_eq!(g.0 + g.2 + HEAD_GAP, w.0);
    assert_eq!((g.2, w.2), (ghost_width(gw), ghost_width(ww)));
    assert!(wide.search.0 + wide.search.2 < g.0, "the filter is left of the buttons");
    let mid = head((220, 42, 680, 550), tw, cw, gw, ww);
    assert!(mid.count.is_none() && mid.labels && mid.group.is_some());
    let small = head((0, 42, 460, 550), tw, cw, gw, ww);
    assert!(!small.labels && small.group.is_some_and(|r| r.2 == BTN_H));
    let tiny = head((0, 42, 308, 550), tw, cw, gw, ww);
    assert!(tiny.group.is_none() && tiny.window.is_none());
    assert!(tiny.search.2 >= 40 && tiny.search.0 + tiny.search.2 <= tiny.close.0, "{tiny:?}");
    for h in [wide, mid, small, tiny] {
        assert!(h.search.1 >= 42 && h.search.1 + h.search.3 <= 42 + HEAD_H);
        assert!(h.close.1 >= 42 && h.close.1 + h.close.3 <= 42 + HEAD_H);
    }
}

#[test]
fn the_scrollbar_thumb_is_in_proportion_and_ends_at_the_track() {
    assert_eq!(thumb(400, 500, 0), None);
    let (top, h) = thumb(1000, 500, 0).unwrap();
    assert_eq!((top, h), (0, 250));
    assert_eq!(thumb(1000, 500, 500), Some((250, 250)));
    assert_eq!(thumb(1000, 500, 9999).map(|t| t.0 + t.1), Some(500), "scrolling past the end is the end");
    assert_eq!(thumb(1_000_000, 500, 0).unwrap().1, 20, "never smaller than a grip");
}

#[test]
fn clicks_go_where_the_things_are_drawn_and_run_on_release() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = sample().shown();
    let mut card1 = None;
    o.layout(|it| {
        if let Item::Card(ci, r) = it
            && o.cards[ci].id == 2
        {
            card1 = Some(r);
        }
    });
    let r = card1.unwrap();
    let (x, y) = ((r.0 + 40) as f32, (r.1 + 30 + AREA.1 + HEAD_H - o.scroll) as f32);
    let click = |x, y, pressed| Click { x, y, pressed, time: 0 };
    assert_eq!(o.pointer(x, y, &cx), Out::Redraw);
    assert_eq!(o.over, Some(Hit::Card(2)));
    assert_eq!(o.cursor(x, y, &cx), Cursor::Pointer);
    assert_eq!(o.button(click(x, y, true), &cx), Out::Redraw);
    assert_eq!(o.selected_id(), Some(2), "a press selects the card");
    assert_eq!(o.button(click(x, y, false), &cx), Out::Run(Cmd::Go(2).encode()));
    o.button(click(x, y, true), &cx);
    assert_eq!(o.button(click(x, 5.0, false), &cx), Out::Redraw);
    let close = Overview::close_box(r);
    let (cx_, cy_) = ((close.0 + 9) as f32, (close.1 + 9 + AREA.1 + HEAD_H - o.scroll) as f32);
    o.pointer(cx_, cy_, &cx);
    assert_eq!(o.over, Some(Hit::CardClose(2)));
    o.button(click(cx_, cy_, true), &cx);
    assert_eq!(o.button(click(cx_, cy_, false), &cx), Out::Act(Cmd::Close(2).encode()));
    let one = Overview::new(vec![Card { current: true, ..card(1, "a", None) }], vec![], AREA);
    let mut r1 = (0, 0, 0, 0);
    one.layout(|it| {
        if let Item::Card(_, r) = it {
            r1 = r;
        }
    });
    let close = Overview::close_box(r1);
    assert_eq!(one.hit_at(&text, (close.0 + 9) as f32, (close.1 + 9 + AREA.1 + HEAD_H) as f32), Some(Hit::Card(1)));
    let h = o.head(&text);
    let mid = |r: Rect| ((r.0 + r.2 / 2) as f32, (r.1 + r.3 / 2) as f32);
    let go = |o: &mut Overview, at: (f32, f32)| {
        o.button(click(at.0, at.1, true), &cx);
        o.button(click(at.0, at.1, false), &cx)
    };
    assert_eq!(go(&mut o, mid(h.window.unwrap())), Out::Act(Cmd::NewWindow.encode()));
    assert_eq!(go(&mut o, mid(h.close)), Out::Close);
    o.sel = Some(4);
    assert_eq!(go(&mut o, mid(h.group.unwrap())), Out::Act(Cmd::NewGroup(None).encode()), "the dialog opens empty, not around the selected window");
    assert_eq!(o.cursor(mid(h.search).0, mid(h.search).1, &cx), Cursor::Text);
    let mut sec0 = None;
    o.layout(|it| {
        if let Item::Sec(s, r) = it
            && s.group == Some(0)
        {
            sec0 = Some(r);
        }
    });
    let b = o.add_box(&text, sec0.unwrap());
    let at = (mid(b).0, mid(b).1 + (AREA.1 + HEAD_H - o.scroll) as f32);
    assert_eq!(go(&mut o, at), Out::Act(Cmd::AddTo(0).encode()));
    let (chip, _) = o.chip(&text, sec0.unwrap(), &o.groups[0]);
    assert_eq!((chip.2 > 9 + 8 + 6 + 9, chip.3), (true, SEC_HEAD));
    let at = (mid(chip).0, mid(chip).1 + (AREA.1 + HEAD_H - o.scroll) as f32);
    o.pointer(at.0, at.1, &cx);
    assert_eq!((o.over, o.cursor(at.0, at.1, &cx)), (Some(Hit::Chip(0)), Cursor::Pointer));
    assert_eq!(go(&mut o, at), Out::Act(Cmd::EditGroup(0).encode()));
    assert!(chip.0 + chip.2 < b.0, "the chip ends before the add button");
    assert!(o.contains(500.0, 300.0, &cx) && !o.contains(100.0, 300.0, &cx));
    assert_eq!(o.hit_at(&text, 100.0, 300.0), None);
}

#[test]
fn a_card_carried_to_a_section_or_the_tile_goes_there_and_esc_puts_it_back() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = Overview { area: (AREA.0, AREA.1, AREA.2, 1400), ..sample().shown() };
    let click = |x, y, pressed| Click { x, y, pressed, time: 0 };
    let find = |o: &Overview| {
        let (mut card, mut docs, mut tile, mut none) = ((0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0));
        o.layout(|it| match it {
            Item::Card(ci, r) if o.cards[ci].id == 5 => card = r,
            Item::Sec(s, r) if s.group == Some(1) => docs = r,
            Item::Sec(s, r) if s.group.is_none() => none = r,
            Item::Tile(r) => tile = r,
            _ => {}
        });
        let at = |r: Rect| ((r.0 + 40) as f32, (r.1 + 6 + AREA.1 + HEAD_H - o.scroll) as f32);
        (at(card), at(docs), at(tile), at(none))
    };
    let (card, ..) = find(&o);
    o.button(click(card.0, card.1, true), &cx);
    assert_eq!(o.drag.map(|d| (d.id, d.moved)), Some((5, false)));
    assert_eq!(o.pointer(card.0 + 2.0, card.1 + 1.0, &cx), Out::Redraw, "the lift only");
    assert_eq!(o.drag.map(|d| d.moved), Some(false), "under 5 px it is not a drag");
    assert_eq!(o.button(click(card.0, card.1, false), &cx), Out::Run(Cmd::Go(5).encode()));
    assert!(o.drag.is_none());
    let (card, docs, ..) = find(&o);
    o.button(click(card.0, card.1, true), &cx);
    o.pointer(docs.0, docs.1, &cx);
    assert_eq!((o.drag.map(|d| d.moved), o.drop, o.over), (Some(true), Some(Drop::Section(Some(1))), None), "the pointer lights nothing while it carries");
    assert!(o.dragged(5) && !o.dragged(4));
    assert_eq!(o.button(click(docs.0, docs.1, false), &cx), Out::Act(Cmd::Move.encode()));
    assert_eq!((o.dropped.take(), o.drag, o.drop), (Some((5, Some(1))), None, None));
    let (card, _, _, none) = find(&o);
    o.button(click(card.0, card.1, true), &cx);
    o.pointer(none.0, none.1, &cx);
    assert_eq!(o.drop, Some(Drop::Section(None)));
    assert_eq!(o.button(click(none.0, none.1, false), &cx), Out::Act(Cmd::Move.encode()));
    assert_eq!(o.dropped.take(), Some((5, None)));
    let (card, _, tile, _) = find(&o);
    o.button(click(card.0, card.1, true), &cx);
    o.pointer(tile.0, tile.1, &cx);
    assert_eq!(o.drop, Some(Drop::Tile));
    assert_eq!(o.button(click(tile.0, tile.1, false), &cx), Out::Act(Cmd::NewGroup(Some(5)).encode()));
    let (card, docs, ..) = find(&o);
    o.button(click(card.0, card.1, true), &cx);
    o.pointer(docs.0, docs.1, &cx);
    assert!(o.handles_escape());
    assert_eq!(o.key(&typed("x"), &cx), Out::None);
    assert_eq!(o.key(&key(sym::ESCAPE), &cx), Out::Redraw);
    assert_eq!((o.drag, o.drop, o.handles_escape()), (None, None, false));
    assert_eq!(o.button(click(docs.0, docs.1, false), &cx), Out::Redraw);
    assert_eq!(o.dropped, None);
    o.button(click(card.0, card.1, true), &cx);
    o.pointer(card.0, AREA.1 as f32 + 10.0, &cx);
    assert_eq!(o.drop, None);
    assert_eq!(o.button(click(card.0, AREA.1 as f32 + 10.0, false), &cx), Out::Redraw);
    assert_eq!(o.dropped, None);
    let r = Overview::close_box(find_card(&o, 2));
    let (cx_, cy_) = ((r.0 + 9) as f32, (r.1 + 9 + AREA.1 + HEAD_H - o.scroll) as f32);
    o.pointer(cx_, cy_, &cx);
    o.button(click(cx_, cy_, true), &cx);
    assert_eq!(o.drag, None);
}

fn find_card(o: &Overview, id: u32) -> Rect {
    let mut r = (0, 0, 0, 0);
    o.layout(|it| {
        if let Item::Card(ci, b) = it
            && o.cards[ci].id == id
        {
            r = b;
        }
    });
    r
}

#[test]
fn the_wheel_scrolls_the_body_inside_its_range() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut o = sample().shown();
    let max = o.max_scroll();
    assert!(max > 100, "{max}");
    assert_eq!(o.scroll(60.0, 400.0, 300.0, &cx), Out::Redraw);
    assert_eq!(o.scroll, 60);
    assert_eq!(o.scroll(-9999.0, 400.0, 300.0, &cx), Out::Redraw);
    assert_eq!(o.scroll, 0);
    assert_eq!(o.scroll(-5.0, 400.0, 300.0, &cx), Out::None);
    o.scroll(99999.0, 400.0, 300.0, &cx);
    assert_eq!(o.scroll, max);
    o.cards.truncate(1);
    o.settle();
    assert_eq!(o.scroll, o.max_scroll());
}

fn painted(o: &Overview) -> Vec<u32> {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    let mut fb = vec![0u32; 900 * 620];
    let mut p = Paint { fb: &mut fb, w: 900, h: 620, ox: 0, oy: 0, fade: 1.0 };
    o.draw(&mut p, &cx);
    o.draw_grid(&mut p, &mut NoGrid, &cx);
    fb
}

#[test]
fn the_overview_covers_its_workspace_only_and_fades_in() {
    let fb = painted(&sample().shown());
    let at = |x: usize, y: usize| fb[y * 900 + x];
    assert_eq!(at(100, 300), 0, "the panel of windows is not painted over");
    assert_eq!(at(500, 10), 0, "nor the title bar");
    assert_eq!(at(500, 610), 0, "nor the status bar below the workspace");
    assert!(at(235, 70) >> 24 >= 0xf8, "the backdrop is nearly solid");
    let covered = fb.iter().filter(|&&px| px >> 24 != 0).count();
    assert!(covered > 600 * 500, "{covered}");
    assert!(painted(&sample()).iter().all(|&px| px == 0));
}

#[test]
fn the_cards_the_filter_and_the_states_each_paint_differently() {
    let base = painted(&sample().shown());
    let differs = |o: &Overview| painted(o).iter().zip(&base).filter(|(a, b)| a != b).count();
    assert!(differs(&sample().shown().state("serv", None, None, 0)) > 20_000, "a filter removes cards");
    assert!(differs(&sample().shown().state("", Some(2), None, 0)) > 100, "the selection has an outline");
    assert!(differs(&sample().shown().state("", None, Some(1), 0)) > 100, "the pointer lifts and lights a card");
    assert!(differs(&sample().shown().over_close(1)) > 50);
    assert!(differs(&sample().shown().over_button(0)) > 50);
    let tile_hover = differs(&sample().shown().over_button(3));
    assert!(tile_hover == 0, "the tile is below the fold unscrolled: {tile_hover} pixels differ, the tile is at {:?}, the viewport {} tall", {
        let mut at = None;
        sample().layout(|it| if let Item::Tile(r) = it { at = Some(r) });
        at
    }, sample().view_h());
    let max = sample().max_scroll();
    assert!(differs(&sample().shown().state("", None, None, max)) > 20_000);
    assert!(differs(&sample().shown().state("", None, None, max).over_button(3)) > 20_000);
    assert!(differs(&sample().shown().state("zzzz", None, None, 0)) > 20_000, "the message");
}

#[test]
fn a_narrow_or_short_workspace_paints_without_overflowing_the_buffer() {
    let text = Text::load();
    let cx = Cx { g: G, text: &text };
    for area in [(220, 42, 308, 550), (0, 42, 900, 550), (600, 42, 300, 200), (0, 42, 120, 120), (0, 42, 50, 50)] {
        let mut o = sample().shown();
        o.area = area;
        o.settle();
        let mut fb = vec![0u32; 900 * 620];
        let mut p = Paint { fb: &mut fb, w: 900, h: 620, ox: 0, oy: 0, fade: 1.0 };
        o.draw(&mut p, &cx);
        for scroll in [0, 80, 100_000] {
            o.scroll = scroll;
            o.settle();
            o.draw(&mut p, &cx);
        }
    }
}

#[test]
fn the_count_reads_in_both_forms() {
    let o = sample();
    let mut s = String::new();
    o.count_text(&mut s);
    assert!(s.starts_with("5 ") && s.contains('2'), "{s}");
    let mut one = Overview::new(vec![card(1, "a", None)], vec![], AREA);
    s.clear();
    one.count_text(&mut s);
    assert!(s.starts_with("1 ") && s.contains(" 0 "), "{s}");
    one.cards[0].panes = 3;
    assert_eq!(one.section_count(None), 3);
}
