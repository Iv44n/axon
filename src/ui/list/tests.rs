use super::*;
use crate::platform::Mods;

fn key(sym: u32) -> Key {
    Key { sym, ..Key::default() }
}

fn chars(s: &str) -> Vec<char> {
    s.chars().map(fold).collect()
}

fn palette() -> List {
    let mut l = List::default();
    let act = |label: &'static str, keys: &'static str, kw: &'static str, id| Entry { label, keys, keywords: kw, group: "Acciones", mark: Mark::Icon(Icon::Plus), id, ..Entry::default() };
    l.push(act("Nueva ventana", "Alt+N", "pestaña tab", 1));
    l.push(act("Nuevo grupo…", "Alt+G", "agrupar", 2));
    l.push(act("Dividir en columnas", "Alt+\\", "panel dividir", 3));
    l.push(act("Vista general de ventanas", "Alt+O", "ventanas tarjetas", 4));
    l.push(act("Ventanas y grupos a la izquierda", "", "panel posición lateral", 5));
    l.push(act("Ventanas y grupos a la derecha", "", "panel posición lateral", 6));
    l.push(act("Ventanas y grupos arriba (pestañas)", "", "panel posición pestañas", 7));
    l.push(Entry { label: "servidor", desc: "~/lab/servidor · arcton", keywords: "arcton", group: "Ventanas", mark: Mark::Icon(Icon::Prompt), id: 8, keys: "Alt+2" });
    l.push(Entry { label: "arcton", desc: "3 ventanas", keywords: "grupo", group: "Grupos", mark: Mark::Dot(1), id: 9, ..Entry::default() });
    l.filter("");
    l.view = 380;
    l
}

fn labels(l: &List) -> Vec<&str> {
    (0..l.len()).map(|n| l.label(l.index(n).unwrap())).collect()
}

#[test]
fn accents_and_case_are_folded_one_character_for_one() {
    assert_eq!(chars("Pestañas ÉCOLE Çà"), chars("pestanas ecole ca"));
    assert_eq!(fold('Ñ'), 'n');
    assert_eq!(fold('ß'), 'ß', "what NFD does not decompose stays");
    assert_eq!(fold('…'), '…');
}

#[test]
fn a_query_found_whole_scores_100_less_its_position_and_a_subsequence_scores_20() {
    let t = chars("Nuevo grupo… agrupar");
    assert_eq!(score(&chars("nuevo"), &t, None), Some(100));
    assert_eq!(score(&chars("grupo"), &t, None), Some(94));
    let long = chars(&format!("{}x", "a".repeat(100)));
    assert_eq!(score(&chars("x"), &long, None), Some(40));
    assert_eq!(score(&chars("ngp"), &t, None), Some(20));
    assert_eq!(score(&chars("pgn"), &t, None), None);
    assert_eq!(score(&chars("zzz"), &t, None), None);
    assert_eq!(score(&[], &t, None), None);
    assert_eq!(score(&chars("… ag"), &t, None), Some(100 - 11));
}

#[test]
fn the_positions_that_matched_are_reported_for_both_kinds_of_match() {
    let t = chars("Nuevo grupo… agrupar");
    let mut hits = Vec::new();
    score(&chars("grupo"), &t, Some(&mut hits));
    assert_eq!(hits, [6, 7, 8, 9, 10]);
    hits.clear();
    score(&chars("ngp"), &t, Some(&mut hits));
    assert_eq!(hits, [0, 6, 9], "n, then g, then p, each the first one after the last");
}

#[test]
fn with_no_query_everything_is_listed_in_order_under_its_group_headings() {
    let l = palette();
    assert_eq!((l.total(), l.len()), (9, 9));
    let rows: Vec<Row> = l.rows().map(|r| r.row).collect();
    assert_eq!(rows[0], Row::Head(0));
    assert_eq!(rows[1], Row::Item(0));
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Head(_))).count(), 3);
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Item(_))).count(), 9);
    assert_eq!(l.group_name(0), "Acciones");
    assert_eq!(l.group(7), "Ventanas");
    assert_eq!(l.hits(0), &[] as &[u16], "nothing matched without a query");
}

#[test]
fn the_reference_ranks_grupo_this_way_and_ties_keep_their_order() {
    let mut l = palette();
    l.filter("grupo");
    assert_eq!(labels(&l), ["Nuevo grupo…", "Ventanas y grupos a la izquierda", "Ventanas y grupos a la derecha", "Ventanas y grupos arriba (pestañas)", "arcton"]);
    assert_eq!(l.query(), "grupo");
    assert!(l.rows().all(|r| matches!(r.row, Row::Item(_))));
    assert_eq!(l.chosen(), Some(1));
    assert_eq!(l.id(1), 2);
}

#[test]
fn a_query_is_trimmed_folded_and_looks_in_descriptions_and_keywords() {
    let mut l = palette();
    l.filter("  PESTANAS ");
    assert_eq!(labels(&l), ["Ventanas y grupos arriba (pestañas)"]);
    l.filter("tarjetas");
    assert_eq!(labels(&l), ["Vista general de ventanas"], "a keyword finds it");
    l.filter("lab/serv");
    assert_eq!(labels(&l), ["servidor"], "so does the description");
    l.filter("alt+n");
    assert!(l.is_empty(), "the shortcut is not searched");
    l.filter("   ");
    assert_eq!(l.len(), 9, "only spaces is no query");
}

#[test]
fn the_matched_characters_of_the_label_and_of_the_description_are_reported_apart() {
    let mut l = palette();
    l.filter("grupo");
    assert_eq!(l.label_hits(0).collect::<Vec<_>>(), [6, 7, 8, 9, 10]);
    l.filter("arcton");
    assert_eq!(labels(&l), ["arcton", "servidor"]);
    assert_eq!(l.label_hits(0).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    assert_eq!(l.label_hits(1).count(), 0);
    assert_eq!(l.desc_hits(1).collect::<Vec<_>>(), [17, 18, 19, 20, 21, 22]);
    assert_eq!(l.desc_hits(0).count(), 0, "arcton the group has a description that does not match");
}

#[test]
fn at_most_forty_entries_are_shown_for_a_query_and_seventy_for_none() {
    let mut l = List::default();
    for i in 0..100 {
        l.push(Entry { label: "alpha", group: "g", id: i, ..Entry::default() });
    }
    l.filter("");
    assert_eq!(l.len(), MAX_ALL);
    l.filter("alp");
    assert_eq!(l.len(), MAX_QUERY);
    assert_eq!(l.total(), 100);
    assert_eq!(l.id(l.index(0).unwrap()), 0, "ties in the order given");
    assert_eq!(l.id(l.index(39).unwrap()), 39);
}

#[test]
fn up_and_down_wrap_page_home_and_end_stop_and_enter_chooses() {
    let mut l = palette();
    l.filter("a");
    let n = l.len();
    assert!(n > 5);
    assert_eq!(l.key(&key(sym::UP)), Nav::Moved, "wraps to the last");
    assert_eq!(l.selected(), n - 1);
    assert_eq!(l.key(&key(sym::DOWN)), Nav::Moved);
    assert_eq!(l.selected(), 0);
    assert_eq!(l.key(&key(sym::END)), Nav::Moved);
    assert_eq!(l.selected(), n - 1);
    assert_eq!(l.key(&key(sym::END)), Nav::Same);
    assert_eq!(l.key(&key(sym::HOME)), Nav::Moved);
    assert_eq!(l.key(&key(sym::PAGE_DOWN)), Nav::Moved);
    assert_eq!(l.selected(), l.page().min(n - 1));
    l.key(&key(sym::END));
    assert_eq!(l.key(&key(sym::PAGE_DOWN)), Nav::Same, "stops at the end");
    assert_eq!(l.key(&key(sym::PAGE_UP)), Nav::Moved);
    assert_eq!(l.selected(), n - 1 - l.page());
    l.key(&key(sym::HOME));
    assert_eq!(l.key(&key(sym::PAGE_UP)), Nav::Same, "and at the start");
    let want = l.chosen().unwrap();
    assert_eq!(l.key(&key(sym::RETURN)), Nav::Chose(want));
    assert_eq!(l.key(&key(sym::KP_ENTER)), Nav::Chose(want));
}

#[test]
fn keys_that_are_not_the_lists_are_left_alone_and_an_empty_list_chooses_nothing() {
    let mut l = palette();
    assert_eq!(l.key(&key(0x61)), Nav::Ignored);
    assert_eq!(l.key(&key(sym::TAB)), Nav::Ignored);
    assert_eq!(l.key(&key(sym::ESCAPE)), Nav::Ignored);
    assert_eq!(l.key(&Key { sym: sym::DOWN, mods: Mods { alt: true, ..Mods::default() }, ..Key::default() }), Nav::Ignored);
    l.filter("zzzz");
    assert!(l.is_empty());
    assert_eq!(l.key(&key(sym::DOWN)), Nav::Same);
    assert_eq!(l.key(&key(sym::RETURN)), Nav::Same);
    assert_eq!(l.chosen(), None);
}

#[test]
fn rows_are_sized_by_their_metrics_and_a_description_makes_a_row_taller() {
    let l = palette();
    let rows: Vec<Placed> = l.rows().collect();
    assert_eq!(rows[0], Placed { row: Row::Head(0), top: 6, h: 28 });
    assert_eq!(rows[1], Placed { row: Row::Item(0), top: 34, h: 40 });
    let with_desc = rows.iter().find(|r| r.row == Row::Item(7)).unwrap();
    assert_eq!(with_desc.h, 51);
    let sum: i32 = rows.iter().map(|r| r.h).sum();
    assert_eq!(l.content_h(), sum + 12);
    assert_eq!(rows.last().map(|r| r.top + r.h + 6), Some(l.content_h()));
    for w in rows.windows(2) {
        assert_eq!(w[1].top, w[0].top + w[0].h);
    }
}

#[test]
fn the_selection_scrolls_the_list_just_enough_to_stay_in_view() {
    let mut l = palette();
    l.view = 200;
    assert_eq!(l.scroll(), 0);
    assert!(l.overflows());
    l.select(5);
    let r = l.place_of(5).unwrap();
    assert_eq!(l.scroll(), r.top + r.h - 200);
    l.select(1);
    assert_eq!(l.scroll(), l.place_of(1).unwrap().top);
    l.select(0);
    assert_eq!(l.scroll(), 0);
    l.select(8);
    assert_eq!(l.scroll(), l.content_h() - 200);
    l.select(7);
    assert_eq!(l.scroll(), l.content_h() - 200);
}

#[test]
fn choosing_before_the_first_layout_does_not_scroll_anywhere() {
    let mut l = palette();
    l.view = 0;
    l.select(5);
    assert_eq!((l.selected(), l.scroll()), (5, 0), "the viewport is not known yet");
}

#[test]
fn the_wheel_scrolls_by_pixels_and_stops_at_both_ends() {
    let mut l = palette();
    l.view = 200;
    assert!(!l.scroll_by(-30.0), "already at the top");
    assert!(l.scroll_by(48.0));
    assert_eq!(l.scroll(), 48);
    assert!(l.scroll_by(1000.0));
    assert_eq!(l.scroll(), l.content_h() - 200);
    assert!(!l.scroll_by(10.0));
    l.view = 2000;
    l.scroll = 0;
    assert!(!l.scroll_by(100.0) && !l.overflows());
}

#[test]
fn the_scrollbar_thumb_is_in_proportion_and_travels_the_track() {
    let mut l = palette();
    l.view = 200;
    let (top, h) = l.thumb().unwrap();
    assert_eq!(top, 0);
    assert!(h > 20 && h < 200 && h == 200 * 200 / l.content_h());
    l.scroll_by(1e6);
    let (top, h2) = l.thumb().unwrap();
    assert_eq!((top + h2, h2), (200, h), "the thumb ends at the track's end");
    l.view = 2000;
    assert_eq!(l.thumb(), None, "nothing to scroll: no thumb");
    let mut long = List::default();
    for i in 0..70 {
        long.push(Entry { label: "x", id: i, ..Entry::default() });
    }
    long.filter("");
    long.view = 100;
    assert_eq!(long.thumb().unwrap().1, 20);
}

#[test]
fn the_pointer_finds_rows_and_headings_are_not_rows() {
    let mut l = palette();
    l.view = 400;
    assert_eq!(l.row_at(10), None);
    assert_eq!(l.row_at(34), Some(0));
    assert_eq!(l.row_at(73), Some(0));
    assert_eq!(l.row_at(74), Some(1));
    assert_eq!(l.row_at(5000), None);
    assert!(l.hover(80));
    assert_eq!(l.selected(), 1);
    assert!(!l.hover(85), "the same row");
    assert!(!l.hover(10), "a heading changes nothing");
    assert_eq!(l.selected(), 1);
    l.view = 100;
    l.scroll_by(40.0);
    assert_eq!(l.row_at(34), Some(1));
    assert_eq!(l.row_at(0), Some(0));
}

#[test]
fn filtering_again_goes_back_to_the_top_with_the_first_selected() {
    let mut l = palette();
    l.view = 100;
    l.select(7);
    assert!(l.scroll() > 0);
    l.filter("a");
    assert_eq!((l.selected(), l.scroll()), (0, 0));
}

#[test]
fn a_paint_cannot_spill_out_of_its_band() {
    let mut fb = vec![0u32; 50 * 100];
    let mut p = Paint { fb: &mut fb, w: 50, h: 100, ox: 5, oy: 3, fade: 1.0 };
    {
        let mut c = clipped(&mut p, 20, 40);
        c.rrect((-5, 0, 40, 100), 0.0, WHITE, 1.0);
        c.put(0, 19, WHITE, 1.0);
        c.put(0, 40, WHITE, 1.0);
    }
    let rows: Vec<usize> = (0..100).filter(|&y| fb[y * 50..][..50].iter().any(|&px| px != 0)).collect();
    assert_eq!((rows.first(), rows.last()), (Some(&23), Some(&42)));
    assert_eq!(rows.len(), 20);
    let mut fb = vec![0u32; 50 * 100];
    let mut p = Paint { fb: &mut fb, w: 50, h: 100, ox: 5, oy: 3, fade: 1.0 };
    let mut c = clipped(&mut p, -50, 5);
    c.put(0, -4, WHITE, 1.0);
    c.put(0, 4, WHITE, 1.0);
}

#[test]
fn the_list_paints_inside_its_viewport_with_its_selection_and_highlights() {
    let t = Text::load();
    let mut l = palette();
    l.view = 200;
    let paint_it = |l: &List| {
        let mut fb = vec![0u32; 600 * 400];
        let mut p = Paint { fb: &mut fb, w: 600, h: 400, ox: 0, oy: 0, fade: 1.0 };
        paint(&mut p, &t, l, (10, 100, 580, 200), "Nothing matches");
        fb
    };
    l.select(3);
    let fb = paint_it(&l);
    let rows: Vec<usize> = (0..400).filter(|&y| fb[y * 600..][..600].iter().any(|&px| px != 0)).collect();
    assert!(rows.first().is_some_and(|&y| y >= 100) && rows.last().is_some_and(|&y| y < 300), "{:?}..{:?}", rows.first(), rows.last());
    l.filter("grupo");
    let lit = paint_it(&l);
    let amber = |px: u32| (px >> 16 & 255) > 200 && (px >> 8 & 255) > 140 && (px & 255) < 140;
    assert!(lit.iter().any(|&px| amber(px)), "the matched characters are amber");
    assert!(!fb.iter().any(|&px| amber(px)), "and nothing is amber without a query");
    l.filter("zzzz");
    assert!(paint_it(&l).iter().any(|&px| px != 0));
}

#[test]
fn the_footer_draws_caps_and_labels_after_a_hairline() {
    let t = Text::load();
    let mut fb = vec![0u32; 600 * 60];
    let mut p = Paint { fb: &mut fb, w: 600, h: 60, ox: 0, oy: 0, fade: 1.0 };
    let hints: [Hint; 2] = [(&[Cap::Icon(Icon::Up), Cap::Icon(Icon::Down)], "move"), (&[Cap::Text("Esc")], "close")];
    paint_footer(&mut p, &t, (0, 10, 580, FOOT_H), &hints);
    assert!(fb[10 * 600 + 300] >> 24 != 0, "the hairline");
    assert_eq!(fb[9 * 600 + 300], 0);
    assert!((10..10 + FOOT_H as usize).any(|y| fb[y * 600..][..600].iter().filter(|&&px| px != 0).count() > 40));
}
