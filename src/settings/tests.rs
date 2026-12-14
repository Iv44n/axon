use super::*;
use crate::platform::Mods;
use std::time::{Duration, Instant};

fn fams() -> Vec<(String, PathBuf)> {
    vec![("Alpha Mono".into(), "/fonts/Alpha.ttf".into()), ("Beta Mono".into(), "/fonts/Beta.ttf".into())]
}

fn open() -> Settings {
    Settings::new(&FontCfg::default(), 0.88, fams())
}

fn key(sym: u32, shift: bool) -> Key {
    Key { sym, text: String::new(), mods: Mods { shift, ctrl: false, alt: false } }
}

fn typed(text: &str) -> Key {
    Key { sym: 0, text: text.into(), mods: Mods::default() }
}

fn type_all(s: &mut Settings, text: &str) {
    for c in text.chars() {
        s.key(&typed(&c.to_string()));
    }
}

fn alt(sym: u32) -> Key {
    Key { sym, text: String::new(), mods: Mods { alt: true, ..Mods::default() } }
}

fn win(s: &Settings, x: i32, y: i32) -> (f32, f32) {
    ((s.rect.0 + x) as f32 + 0.5, (s.rect.1 + y) as f32 + 0.5)
}

fn hit_at(s: &Settings, x: i32, y: i32) -> Hit {
    let (fx, fy) = win(s, x, y);
    s.hit(fx, fy)
}

fn click(s: &mut Settings, x: i32, y: i32) -> Effect {
    let (fx, fy) = win(s, x, y);
    s.press(fx, fy)
}

fn move_to(s: &mut Settings, x: i32, y: i32) -> Effect {
    let (fx, fy) = win(s, x, y);
    s.pointer(fx, fy)
}

fn mid(s: &Settings, row: Row) -> i32 {
    let lay = s.lay(row.page());
    let i = row.index();
    s.body_y(lay.top[i] + lay.h[i] / 2)
}

fn on_chips_page() -> Settings {
    let mut s = open();
    s.set_page(Page::Input);
    s.draft.input.inline = true;
    s.orig.input.inline = true;
    s
}

#[test]
fn the_box_is_372_px_or_62_percent_of_a_narrow_window() {
    assert_eq!(Dock::panel_width(1000), 372);
    assert_eq!(Dock::panel_width(900), 372);
    assert_eq!(Dock::panel_width(500), 310);
    assert_eq!(Dock::panel_width(300), 186);
}

#[test]
fn the_reference_measures_come_out_of_the_layout() {
    let s = open();
    assert_eq!((s.ctrl_x(), s.ctrl_w()), (141, 213));
    let lay = s.lay(Page::Font);
    assert_eq!((lay.top[0], lay.h[0], lay.top[1]), (0, 40, 40), "rows are 40 px, no gap");
    assert_eq!(s.body_y(0), 92, "the first row is 4 px under the body's top, which is at 88");
    assert_eq!(s.tab_rect(Page::Font).1, 51, "the tabs' container starts at 48 and has 3 px of padding");
    assert_eq!(s.foot_top(), 570 - 59);
    assert_eq!(s.close_rect(), (1 + 371 - 8 - 28, 10, 28, 28));
    assert_eq!(s.row_h(Row::Chips), 214);
    let mut r = open();
    r.place((0, 0, 372, 570), true);
    assert_eq!((r.x0(), r.ctrl_x()), (0, 140));
}

#[test]
fn a_radio_row_wraps_its_options_and_grows() {
    let s = open();
    let (x0, l0, lines) = s.radio_at(Row::Mode, 0);
    let (x1, l1, _) = s.radio_at(Row::Mode, 1);
    assert_eq!((x0, l0, x1, l1, lines), (0, 0, 0, 1, 2));
    assert_eq!(s.row_h(Row::Mode), 2 * RADIO_H + RADIO_LINE_GAP + 8);
    assert_eq!(s.radio_at(Row::Clock, 1).1, 0);
    assert_eq!(s.row_h(Row::Clock), 40);
    for row in [Row::Mode, Row::Clock, Row::Cursor, Row::Tabs, Row::Language] {
        for n in 0..options(row).1 {
            let (x, _, _) = s.radio_at(row, n);
            assert!(x + s.radio_w(row, n) <= s.ctrl_w(), "{row:?} {n}");
        }
    }
}

#[test]
fn the_tabs_fit_the_panel_and_every_row_fits_its_page() {
    let s = open();
    assert!(s.tabs_w() + 2 * EDGE <= Dock::PANEL_W, "{}", s.tabs_w());
    assert!(Page::ALL.iter().all(|&p| s.tab_rect(p).0 + s.tab_rect(p).2 <= s.x0() + EDGE + s.tabs_w()));
    let mut t = open();
    assert_eq!(t.max_scroll(), 0);
    t.page = Page::Windows;
    assert_eq!(t.max_scroll(), 0);
    t.page = Page::Input;
    assert!(t.max_scroll() > 0);
}

#[test]
fn hit_testing_finds_each_control() {
    let s = open();
    let (cx, cw) = (s.ctrl_x(), s.ctrl_w());
    let (tx, tw) = s.track();
    assert!(matches!(hit_at(&s, tx + tw / 2, mid(&s, Row::Size)), Hit::Slider(Row::Size, t) if (t - 0.5).abs() < 0.02));
    assert!(matches!(hit_at(&s, tx, mid(&s, Row::Opacity)), Hit::Slider(Row::Opacity, t) if t == 0.0), "the left end of the track");
    assert_eq!(hit_at(&s, cx + 5, mid(&s, Row::Family)), Hit::Arrow(-1));
    assert_eq!(hit_at(&s, cx + cw - 5, mid(&s, Row::Family)), Hit::Arrow(1));
    assert_eq!(hit_at(&s, cx + 60, mid(&s, Row::Family)), Hit::Row(Row::Family), "the name box is the row");
    assert_eq!(hit_at(&s, cx + 10, mid(&s, Row::Bold)), Hit::Toggle(Row::Bold));
    assert_eq!(hit_at(&s, cx + 80, mid(&s, Row::Bold)), Hit::Row(Row::Bold), "beside the pill only the row is lit");
    let v = s.value_rect(mid(&s, Row::Size));
    assert_eq!(hit_at(&s, v.0 + 5, v.1 + 5), Hit::Value(Row::Size));
    let c = s.close_rect();
    assert_eq!(hit_at(&s, c.0 + 3, c.1 + 3), Hit::Close);
    let t = s.tab_rect(Page::Windows);
    assert_eq!(hit_at(&s, t.0 + 3, t.1 + 3), Hit::Tab(Page::Windows));
    let b = s.button_rect();
    assert_eq!(hit_at(&s, b.0 + 5, b.1 + 5), Hit::Defaults);
    assert_eq!(hit_at(&s, 30, 20), Hit::Panel, "the header's blank");
    assert_eq!(hit_at(&s, 3, 150), Hit::Panel, "the body's padding");
    assert_eq!(hit_at(&s, -5, 100), Hit::Outside);
    assert_eq!(hit_at(&s, Dock::PANEL_W + 5, 100), Hit::Outside);
}

#[test]
fn a_box_elsewhere_in_the_window_is_found_where_it_is() {
    let mut s = open();
    s.place((600, 42, 372, 570), false);
    let y = mid(&s, Row::Bold);
    assert_eq!(s.hit(600.0 + s.ctrl_x() as f32 + 10.0, 42.0 + y as f32), Hit::Toggle(Row::Bold));
    assert_eq!(s.hit(10.0, 42.0 + y as f32), Hit::Outside);
    assert_eq!(s.x0(), 1);
}

#[test]
fn dragging_a_slider_sets_snapped_values_and_settles_on_release() {
    let mut s = open();
    let (tx, tw) = s.track();
    let y = mid(&s, Row::Size);
    assert_eq!(click(&mut s, tx + 7, y), Effect::Apply);
    assert_eq!(s.draft.font.size, 8.0);
    assert!(!s.settled(), "a drag is not a moment to write the file");
    assert_eq!(move_to(&mut s, tx + tw + 300, y), Effect::Apply, "past the end: clamped");
    assert_eq!(s.draft.font.size, 40.0);
    move_to(&mut s, tx + tw / 2, y + 200);
    assert_eq!(s.draft.font.size, 24.0);
    assert_eq!(s.release(), Effect::Settled);
    assert!(s.settled());
    let before = s.draft.clone();
    assert_ne!(move_to(&mut s, tx, y), Effect::Apply);
    assert_eq!(s.draft, before, "after the release the pointer only hovers");
    assert_eq!(s.release(), Effect::None);
}

#[test]
fn values_snap_to_their_step_and_print_cleanly() {
    let mut d = Draft::defaults();
    d.set(Row::Opacity, 0.8765);
    assert_eq!(d.opacity, 0.88);
    d.set(Row::Weight, 447.0);
    assert_eq!(d.font.weight, 450);
    d.set(Row::Line, 1.234);
    assert_eq!(d.font.line_height, 1.25);
    d.set(Row::Spacing, 0.3);
    assert_eq!(d.text(Row::Spacing), "+0.5");
    d.set(Row::Spacing, 0.0);
    assert_eq!(d.text(Row::Spacing), "0");
    d.set(Row::Size, 1000.0);
    assert_eq!(d.font.size, 40.0);
    assert_eq!(d.text(Row::Opacity), "0.88");
    d.set(Row::SideW, 221.0);
    assert_eq!(d.windows.side_w, 220);
    d.set(Row::SideW, 1000.0);
    assert_eq!(d.windows.side_w, 320);
    d.set(Row::SideW, 0.0);
    assert_eq!((d.windows.side_w, d.text(Row::SideW)), (160, "160".to_string()));
}

#[test]
fn the_keyboard_moves_between_rows_and_adjusts_values() {
    let mut s = open();
    assert_eq!(s.key(&key(sym::DOWN, false)), Effect::Redraw);
    assert_eq!(s.row(), Row::Size);
    assert_eq!(s.key(&key(sym::RIGHT, false)), Effect::Apply);
    assert_eq!(s.draft.font.size, 16.0);
    s.key(&key(sym::LEFT, true));
    assert_eq!(s.draft.font.size, 11.0);
    s.key(&key(sym::UP, false));
    s.key(&key(sym::UP, false));
    assert!(s.tabs_focus);
    s.key(&key(sym::UP, false));
    assert_eq!((s.row(), s.tabs_focus), (Row::Blur, false));
    s.key(&key(sym::RIGHT, false));
    assert!(s.draft.blur, "left and right flip a switch");
    s.key(&key(sym::UP, false));
    assert_eq!(s.row(), Row::Opacity);
    s.key(&key(sym::LEFT, false));
    assert_eq!(s.draft.opacity, 0.86);
    assert_eq!(s.key(&key(0x20, false)), Effect::None);
    s.sel = Row::Bold.index();
    assert_eq!(s.key(&key(0x20, false)), Effect::Apply);
    assert!(!s.draft.font.bold);
    s.key(&key(sym::RETURN, false));
    assert!(s.draft.font.bold, "Enter does what Space does on a switch");
    assert_eq!(s.key(&key(0x61, false)), Effect::None);
    assert_eq!(s.key(&key(sym::ESCAPE, false)), Effect::Close);
}

#[test]
fn the_keyboard_skips_rows_that_do_nothing_now() {
    let mut s = open();
    s.set_page(Page::Input);
    assert_eq!(s.row(), Row::Mode);
    s.key(&key(sym::DOWN, false));
    assert_eq!(s.row(), Row::Cursor);
    s.key(&key(sym::DOWN, false));
    assert_eq!(s.row(), Row::Autosuggest);
    s.key(&key(sym::DOWN, false));
    assert!(s.tabs_focus, "after the last row the tab bar, as Tab goes round in the reference");
    s.key(&key(sym::DOWN, false));
    assert_eq!((s.row(), s.tabs_focus), (Row::Mode, false), "and round again");
    s.key(&key(sym::UP, false));
    s.key(&key(sym::UP, false));
    assert_eq!(s.row(), Row::Autosuggest);
    s.draft.input.inline = true;
    s.key(&key(sym::UP, false));
    assert_eq!(s.row(), Row::Chips);
    s.set_page(Page::Windows);
    s.choose(Row::Tabs, 2);
    s.key(&key(sym::DOWN, false));
    assert_eq!(s.row(), Row::Language);
    s.key(&key(sym::DOWN, false));
    s.key(&key(sym::DOWN, false));
    assert_eq!(s.row(), Row::Tabs);
}

#[test]
fn page_keys_and_ctrl_tab_switch_pages() {
    let mut s = open();
    s.key(&key(sym::PAGE_DOWN, false));
    assert_eq!(s.page, Page::Input);
    s.key(&key(sym::PAGE_DOWN, false));
    assert_eq!(s.page, Page::Windows);
    s.key(&key(sym::PAGE_DOWN, false));
    assert_eq!(s.page, Page::Font, "wraps");
    s.key(&key(sym::PAGE_UP, false));
    assert_eq!(s.page, Page::Windows);
    s.key(&Key { sym: sym::TAB, text: String::new(), mods: Mods { ctrl: true, ..Mods::default() } });
    assert_eq!(s.page, Page::Font);
    s.set_page(Page::Windows);
    for _ in 0..4 {
        s.key(&key(sym::DOWN, false));
    }
    assert!(s.tabs_focus, "four rows, then the tab bar");
    s.key(&key(sym::DOWN, false));
    assert_eq!(s.row(), Row::Tabs);
}

#[test]
fn the_tab_bar_has_the_keyboard_first_and_the_arrows_change_page_there() {
    let mut s = open();
    s.tabs_focus = true;
    assert_eq!(s.key(&key(sym::RIGHT, false)), Effect::Redraw);
    assert_eq!((s.page, s.tabs_focus), (Page::Input, true));
    s.key(&key(sym::RIGHT, false));
    s.key(&key(sym::RIGHT, false));
    assert_eq!(s.page, Page::Font, "wraps");
    s.key(&key(sym::LEFT, false));
    assert_eq!(s.page, Page::Windows);
    s.key(&key(sym::LEFT, false));
    s.key(&key(sym::LEFT, false));
    assert_eq!((s.key(&typed("5")), s.key(&key(0x20, false))), (Effect::None, Effect::None));
    assert!(s.edit.is_none() && s.draft == open().draft);
    s.key(&key(sym::DOWN, false));
    assert_eq!((s.tabs_focus, s.row()), (false, Row::Family));
    s.key(&key(sym::UP, false));
    assert!(s.tabs_focus);
    assert_eq!(s.key(&key(sym::ESCAPE, false)), Effect::Close);
    let t = s.tab_rect(Page::Input);
    s.tabs_focus = false;
    click(&mut s, t.0 + 3, t.1 + 3);
    assert!(s.tabs_focus);
    let (cx, y) = (s.ctrl_x(), mid(&s, Row::Mode));
    click(&mut s, cx + 10, y);
    assert!(!s.tabs_focus);
    let (w, h) = (400usize, 600usize);
    let frame = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    s.tabs_focus = true;
    let on = frame(&s);
    s.focus = false;
    assert_ne!(on, frame(&s), "the keyboard is elsewhere: no ring");
    s.focus = true;
    s.tabs_focus = false;
    assert_ne!(on, frame(&s));
}

#[test]
fn a_long_label_wraps_inside_its_column_and_the_row_grows() {
    let s = open();
    let (l, n) = s.label_lines("Letter spacing");
    assert_eq!((n, l[0]), (1, "Letter spacing"));
    let (l, n) = s.label_lines("Espaciado de letras");
    assert_eq!((n, l[0], l[1]), (2, "Espaciado de", "letras"));
    let (l, n) = s.label_lines("Autosugerencias");
    assert_eq!((n, l[0]), (1, "Autosugerencias"), "a single word is never split");
    let (l, n) = s.label_lines("uno dos tres cuatro cinco seis siete ocho");
    assert_eq!(n, 3);
    assert!(l.iter().all(|x| !x.is_empty()) && l.join(" ") == "uno dos tres cuatro cinco seis siete ocho");
    assert_eq!((Settings::label_h(1), Settings::label_h(2), Settings::label_h(3)), (0, 44, 63));
}

#[test]
fn the_font_picker_cycles_through_default_and_the_installed_families() {
    let mut s = open();
    assert_eq!(s.family_label(), "Default (JetBrains Mono)");
    s.pick(1);
    assert_eq!(s.family_label(), "Alpha Mono");
    assert!(s.draft.font.family.is_some());
    s.pick(1);
    s.pick(1);
    assert_eq!(s.family_label(), "Default (JetBrains Mono)", "wraps after the last family");
    assert_eq!(s.draft.font.family, None);
    s.pick(-1);
    assert_eq!(s.family_label(), "Beta Mono");
    let (cx, y) = (s.ctrl_x(), mid(&s, Row::Family));
    assert_eq!(click(&mut s, cx + 5, y), Effect::Apply);
    assert_eq!(s.family_label(), "Alpha Mono");
}

#[test]
fn a_configured_font_the_scan_did_not_list_still_has_a_stop() {
    let cfg = FontCfg { family: Some("/home/me/fonts/Odd.ttf".into()), ..FontCfg::default() };
    assert_eq!(Settings::new(&cfg, 0.88, fams()).family_label(), "Odd.ttf");
    let cfg = FontCfg { family: Some("beta mono".into()), ..FontCfg::default() };
    assert_eq!(Settings::new(&cfg, 0.88, fams()).family_label(), "Beta Mono");
}

#[test]
fn changes_lists_only_what_differs_and_defaults_resets_everything() {
    let mut s = open();
    assert!(s.changes().is_empty());
    s.draft.set(Row::Weight, 600.0);
    s.draft.font.bold = false;
    s.pick(2);
    let keys: Vec<&str> = s.changes().iter().map(|c| c.0).collect();
    assert_eq!(keys, ["font.family", "font.weight", "font.bold"]);
    assert_eq!(s.changes()[1].1.as_deref(), Some("600"));
    s.saved();
    assert!(s.changes().is_empty());
    let b = s.button_rect();
    assert_eq!(click(&mut s, b.0 + 3, b.1 + 3), Effect::Apply);
    assert_eq!(s.draft, Draft::defaults());
    assert_eq!(s.family_label(), "Default (JetBrains Mono)");
    assert!(s.changes().iter().any(|c| c.0 == "font.weight"), "reset values count as changes against the saved ones");
}

#[test]
fn reset_writes_the_smoothing_and_hinting_it_puts_back() {
    let cfg = FontCfg { smoothing: crate::config::Smoothing::Gray, hinting: false, ..FontCfg::default() };
    let mut s = Settings::new(&cfg, 0.88, fams());
    assert!(s.changes().is_empty());
    let b = s.button_rect();
    assert_eq!(click(&mut s, b.0 + 3, b.1 + 3), Effect::Apply);
    assert_eq!(s.draft.font.smoothing, crate::config::Smoothing::Rgb);
    let c = s.changes();
    let get = |k: &str| c.iter().find(|x| x.0 == k).and_then(|x| x.1.clone());
    assert_eq!(get("font.smoothing").as_deref(), Some("\"rgb\""));
    assert_eq!(get("font.hinting").as_deref(), Some("true"));
    let mut text = String::new();
    for (full, v) in &c {
        let (sec, key) = full.split_once('.').unwrap();
        text = config::set_key(&text, sec, key, v.as_deref());
    }
    let mut w = Vec::new();
    let back = config::parse(&text, &mut w);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!((back.font.smoothing, back.font.hinting), (crate::config::Smoothing::Rgb, true));
}

#[test]
fn the_windows_and_input_settings_are_written_under_their_file_keys() {
    let mut s = open();
    s.draft.windows = WindowsCfg { tabs: TabsPos::Right, side: false, side_w: 260, ..WindowsCfg::default() };
    s.draft.input.autosuggest = false;
    s.draft.input.inline = true;
    s.draft.input.clock24 = true;
    s.draft.input.cursor = CursorKind::Bar;
    let c = s.changes();
    let get = |k: &str| c.iter().find(|x| x.0 == k).and_then(|x| x.1.clone());
    assert_eq!(get("windows.tabs").as_deref(), Some("\"right\""));
    assert_eq!(get("windows.side").as_deref(), Some("false"));
    assert_eq!(get("windows.side_width").as_deref(), Some("260"));
    assert_eq!(get("input.autosuggest").as_deref(), Some("false"));
    assert_eq!(get("input.mode").as_deref(), Some("\"chips\""));
    assert_eq!(get("input.clock").as_deref(), Some("\"24h\""));
    assert_eq!(get("input.cursor").as_deref(), Some("\"bar\""));
    let mut text = String::new();
    for (full, v) in &c {
        let (sec, key) = full.split_once('.').unwrap();
        text = config::set_key(&text, sec, key, v.as_deref());
    }
    let mut w = Vec::new();
    let back = config::parse(&text, &mut w);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!((back.windows, back.input.autosuggest, back.input.cursor), (s.draft.windows.clone(), false, CursorKind::Bar));
    let mut t = open();
    t.follow_windows(&WindowsCfg { side: false, ..WindowsCfg::default() });
    assert!(!t.draft.windows.side && t.changes().is_empty());
    let mut t = open();
    t.follow_tabs(&WindowsCfg { tabs: TabsPos::Top, ..WindowsCfg::default() });
    assert_eq!(t.draft.windows.tabs, TabsPos::Top);
    assert!(t.changes().is_empty());
    let mut t = open();
    t.draft.windows.tabs = TabsPos::Right;
    t.follow_windows(&WindowsCfg { tabs: TabsPos::Right, side: false, ..WindowsCfg::default() });
    assert_eq!(t.changes().iter().map(|c| c.0).collect::<Vec<_>>(), ["windows.tabs"], "the position is still to be saved");
}

#[test]
fn the_defaults_put_the_windows_and_the_input_back_too() {
    let mut s = open().with_windows(&WindowsCfg { tabs: TabsPos::Top, side: false, side_w: 300, ..WindowsCfg::default() }).with_input(&InputCfg { inline: true, chips: vec![Chip::Dir], clock24: true, autosuggest: false, ..Default::default() });
    s.defaults();
    assert_eq!(s.draft.windows, WindowsCfg::default());
    assert_eq!(s.draft.input, InputCfg::default());
    assert!(s.changes().iter().any(|c| c.0 == "windows.tabs"));
}

#[test]
fn the_panel_paints_only_inside_its_box_and_premultiplied() {
    let (w, h) = (700, 700);
    let glass = 0x20101010u32;
    let mut fb = vec![glass; w * h];
    let mut s = open();
    s.place((300, 60, 372, 570), false);
    s.draw(&mut fb, w, h, (10, 8));
    let (x0, y0) = (310, 68);
    let mut inside_changed = 0;
    for y in 0..h {
        for x in 0..w {
            let p = fb[y * w + x];
            if x >= x0 && x < x0 + 372 && y >= y0 && y < y0 + 570 {
                inside_changed += (p != glass) as usize;
            } else {
                assert_eq!(p, glass, "({x}, {y}) is outside the box");
            }
        }
    }
    assert!(inside_changed > 5000, "{inside_changed}");
    for &p in &fb {
        assert!((p >> 16 & 255) <= (p >> 24) + 1 && (p >> 8 & 255) <= (p >> 24) + 1 && (p & 255) <= (p >> 24) + 1);
    }
}

#[test]
fn what_is_scrolled_out_of_the_body_never_draws_over_the_header_or_the_footer() {
    let frame = |s: &Settings| {
        let (w, h) = (400, 600);
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    let mut s = on_chips_page();
    s.focus = false;
    let top = frame(&s);
    assert_eq!(s.scroll_by(10_000), Effect::Redraw);
    assert_eq!(s.scroll, s.max_scroll());
    let end = frame(&s);
    assert_ne!(top, end, "the rows moved");
    let w = 400;
    let rows = |fb: &[u32], a: usize, b: usize| fb[a * w..b * w].to_vec();
    assert_eq!(rows(&top, 0, BODY_Y as usize), rows(&end, 0, BODY_Y as usize));
    let ft = s.foot_top() as usize;
    assert_eq!(rows(&top, ft, 570), rows(&end, ft, 570));
}

#[test]
fn the_input_page_draws_and_the_enabled_chips_are_green() {
    let mut s = on_chips_page();
    s.toggle_chip(Chip::Kube);
    let (w, h) = (400usize, 600usize);
    let mut fb = vec![0u32; w * h];
    s.draw(&mut fb, w, h, (0, 0));
    let slot = |chip: Chip| s.slot_rect(s.slots().iter().position(|&c| c == chip).unwrap());
    let probe = |fb: &[u32], chip: Chip| {
        let (x, y, cw, ch) = slot(chip);
        let px = fb[(s.body_y(y + ch / 2)) as usize * w + (x + cw - 8) as usize];
        ((px >> 16 & 255) as i32, (px >> 8 & 255) as i32, (px & 255) as i32)
    };
    for chip in [Chip::Time, Chip::Dir, Chip::Branch] {
        let (r, g, b) = probe(&fb, chip);
        assert!(g > r + 8 && g > b + 8, "{chip:?}: {r} {g} {b}");
    }
    let (r, g, b) = probe(&fb, Chip::Kube);
    assert!((r - g).abs() < 6 && (g - b).abs() < 6, "{r} {g} {b}");
}

#[test]
fn the_scrollbar_shows_only_when_the_body_overflows() {
    let (w, h) = (400usize, 600usize);
    let col = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        (BODY_Y..s.foot_top()).filter(|&y| fb[y as usize * w + (s.x0() + s.cw() - 5) as usize] != 0).count()
    };
    let mut s = open();
    s.focus = false;
    assert_eq!(col(&s), 0);
    s.set_page(Page::Input);
    assert!(col(&s) > 20, "{}", col(&s));
}

#[test]
fn clicking_a_number_opens_its_box_with_the_value_selected() {
    let mut s = open();
    let v = s.value_rect(mid(&s, Row::Size));
    assert!(matches!(hit_at(&s, v.0 + 10, v.1 + 10), Hit::Value(Row::Size)));
    assert_eq!(click(&mut s, v.0 + 10, v.1 + 10), Effect::Redraw);
    assert_eq!(s.edit, Some(Edit { row: Row::Size, text: "15".into(), selected: true }));
    assert_eq!(s.sel, Row::Size.index());
    assert!(!s.settled(), "while a number is typed nothing is written");
    type_all(&mut s, "2");
    assert_eq!(s.edit.as_ref().unwrap().text, "2");
    type_all(&mut s, "4");
    assert_eq!(s.key(&key(sym::RETURN, false)), Effect::Apply, "Enter commits the box");
    assert_eq!(s.draft.font.size, 24.0);
    assert!(s.edit.is_none() && s.settled());
}

#[test]
fn typed_numbers_may_go_past_the_slider_but_not_the_files_limits() {
    let mut s = open();
    s.sel = Row::Size.index();
    type_all(&mut s, "60");
    s.key(&key(sym::RETURN, false));
    assert_eq!(s.draft.font.size, 60.0);
    s.sel = Row::Size.index();
    type_all(&mut s, "500");
    s.key(&key(sym::RETURN, false));
    assert_eq!(s.draft.font.size, 96.0);
    assert_eq!(s.draft.text(Row::Size), "96");
    s.page = Page::Windows;
    s.sel = Row::SideW.index();
    type_all(&mut s, "250");
    s.key(&key(sym::RETURN, false));
    assert_eq!(s.draft.windows.side_w, 250);
    s.sel = Row::SideW.index();
    type_all(&mut s, "999");
    s.key(&key(sym::RETURN, false));
    assert_eq!(s.draft.windows.side_w, 320);
}

#[test]
fn decimals_signs_and_weights_are_read_as_written() {
    let mut s = open();
    let enter = |s: &mut Settings, row: Row, text: &str| {
        s.sel = row.index();
        type_all(s, text);
        s.key(&key(sym::RETURN, false));
    };
    enter(&mut s, Row::Size, "17.25");
    assert_eq!(s.draft.font.size, 17.25);
    enter(&mut s, Row::Spacing, "-1,5");
    assert_eq!(s.draft.font.letter_spacing, -1.5);
    enter(&mut s, Row::Spacing, "-9");
    assert_eq!(s.draft.font.letter_spacing, -8.0, "clamped to the file's limit");
    enter(&mut s, Row::Weight, "447");
    assert_eq!(s.draft.font.weight, 450);
    enter(&mut s, Row::Line, "1.337");
    assert_eq!(s.draft.font.line_height, 1.337);
    enter(&mut s, Row::Opacity, ".5");
    assert_eq!(s.draft.opacity, 0.5);
    enter(&mut s, Row::Opacity, "0");
    assert_eq!(s.draft.opacity, 0.3);
}

#[test]
fn junk_is_ignored_while_typing_and_an_unreadable_box_changes_nothing() {
    let mut s = open();
    s.sel = Row::Size.index();
    type_all(&mut s, "1a2.3.4-5");
    assert_eq!(s.edit.as_ref().unwrap().text, "12.345", "letters, a second dot and a late minus are dropped");
    type_all(&mut s, "6789");
    assert_eq!(s.edit.as_ref().unwrap().text.len(), EDIT_MAX);
    s.key(&key(sym::BACKSPACE, false));
    assert_eq!(s.edit.as_ref().unwrap().text, "12.345", "the seventh character was kept, Backspace removed it");
    let before = s.draft.clone();
    s.edit = None;
    for bad in ["-", ".", ""] {
        s.sel = Row::Size.index();
        s.start_edit(Row::Size, None);
        s.edit.as_mut().unwrap().text = bad.into();
        assert_eq!(s.key(&key(sym::RETURN, false)), Effect::Redraw, "{bad:?}");
        assert_eq!(s.draft, before);
    }
}

#[test]
fn escape_ends_the_box_not_the_panel_and_other_ways_out_keep_the_number() {
    let mut s = open();
    s.sel = Row::Weight.index();
    type_all(&mut s, "700");
    assert_eq!(s.key(&key(sym::ESCAPE, false)), Effect::Redraw);
    assert!(s.edit.is_none());
    assert_eq!(s.draft.font.weight, 400, "Escape discards what was typed");
    assert_eq!(s.key(&key(sym::ESCAPE, false)), Effect::Close, "with no box open it closes the panel");
    type_all(&mut s, "700");
    assert_eq!(s.key(&key(sym::TAB, false)), Effect::Apply);
    assert_eq!((s.draft.font.weight, s.row()), (700, Row::Bold));
    s.sel = Row::Line.index();
    type_all(&mut s, "1.5");
    assert_eq!(click(&mut s, 30, 20), Effect::Apply, "a click elsewhere keeps the number");
    assert_eq!(s.draft.font.line_height, 1.5);
    s.sel = Row::Size.index();
    type_all(&mut s, "20");
    assert_eq!(s.commit().font.size, 20.0);
}

#[test]
fn digits_do_nothing_on_the_font_and_switch_rows_and_keys_with_ctrl_are_not_typing() {
    let mut s = open();
    assert_eq!(s.key(&typed("5")), Effect::None);
    s.sel = Row::Bold.index();
    assert_eq!(s.key(&typed("5")), Effect::None);
    s.sel = Row::Size.index();
    let ctrl = Key { sym: 0, text: "5".into(), mods: Mods { ctrl: true, shift: false, alt: false } };
    assert_eq!(s.key(&ctrl), Effect::None);
    assert!(s.edit.is_none());
    let v = s.value_rect(mid(&s, Row::Size));
    click(&mut s, v.0 + 10, v.1 + 10);
    type_all(&mut s, "33");
    click(&mut s, v.0 + 10, v.1 + 10);
    assert_eq!(s.draft.font.size, 33.0);
    assert!(s.edit.is_none());
}

#[test]
fn a_box_being_typed_is_painted() {
    let (w, h) = (400usize, 600usize);
    let frame = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    let mut s = open();
    let plain = frame(&s);
    s.sel = Row::Size.index();
    type_all(&mut s, "2");
    assert_ne!(frame(&s), plain);
}

#[test]
fn the_tabs_switch_pages_and_each_page_has_its_own_rows() {
    let mut s = open();
    let t = s.tab_rect(Page::Input);
    assert_eq!(click(&mut s, t.0 + 3, t.1 + 3), Effect::Redraw);
    assert_eq!((s.page, s.row(), s.scroll), (Page::Input, Row::Mode, 0));
    let (tx, tw) = s.track();
    let before = s.draft.clone();
    click(&mut s, tx + tw / 2, 92 + 6 * 40 + 20);
    assert_eq!(s.draft, before);
    let t = s.tab_rect(Page::Windows);
    click(&mut s, t.0 + 3, t.1 + 3);
    assert_eq!((s.page, s.row()), (Page::Windows, Row::Tabs));
    let t = s.tab_rect(Page::Font);
    click(&mut s, t.0 + 3, t.1 + 3);
    assert_eq!((s.page, s.row()), (Page::Font, Row::Family));
}

#[test]
fn the_tab_marker_slides_to_the_page_and_back_to_rest() {
    let mut s = open();
    let (x, w) = s.marker();
    assert_eq!((x, w), (s.tab_rect(Page::Font).0 as f32, s.tab_rect(Page::Font).2 as f32));
    s.set_page(Page::Windows);
    assert!(s.animating());
    let (x1, w1) = s.marker();
    assert_eq!((x1, w1), (x, w), "it starts where it was");
    let t = Instant::now();
    s.step(t);
    s.step(t + Duration::from_millis(110));
    let (xm, wm) = s.marker();
    let to = s.tab_rect(Page::Windows);
    assert!(xm > x && xm < to.0 as f32, "{xm}");
    assert!(wm > w.min(to.2 as f32) - 0.5 && wm < w.max(to.2 as f32) + 0.5);
    assert!(!s.step(t + Duration::from_millis(600)));
    assert_eq!(s.marker(), (to.0 as f32, to.2 as f32));
}

#[test]
fn the_choices_set_the_mode_the_clock_the_cursor_and_the_language() {
    let mut s = open();
    s.set_page(Page::Input);
    let opt = |s: &Settings, row: Row, n: usize| {
        let (x, line, _) = s.radio_at(row, n);
        let (top, h) = {
            let lay = s.lay(Page::Input);
            (s.body_y(lay.top[row.index()]), lay.h[row.index()])
        };
        let lines = s.radio_at(row, 0).2;
        let block = lines * RADIO_H + (lines - 1) * RADIO_LINE_GAP;
        (s.ctrl_x() + x + 20, top + (h - block) / 2 + line * (RADIO_H + RADIO_LINE_GAP) + RADIO_H / 2)
    };
    let (x, y) = opt(&s, Row::Clock, 1);
    assert_eq!(click(&mut s, x, y), Effect::None);
    assert!(!s.draft.input.clock24);
    let (x, y) = opt(&s, Row::Mode, 1);
    assert_eq!(hit_at(&s, x, y), Hit::Choice(Row::Mode, 1));
    assert_eq!(click(&mut s, x, y), Effect::Apply);
    assert!(s.draft.input.inline);
    let (x, y) = opt(&s, Row::Clock, 1);
    assert_eq!(click(&mut s, x, y), Effect::Apply);
    assert!(s.draft.input.clock24);
    let (x, y) = opt(&s, Row::Mode, 0);
    click(&mut s, x, y);
    assert!(!s.draft.input.inline);
    let (x, y) = opt(&s, Row::Cursor, 2);
    click(&mut s, x, y);
    assert_eq!(s.draft.input.cursor, CursorKind::Underline);
    s.sel = Row::Cursor.index();
    s.key(&key(sym::LEFT, false));
    assert_eq!(s.draft.input.cursor, CursorKind::Bar);
    s.key(&key(sym::LEFT, false));
    s.key(&key(sym::LEFT, false));
    assert_eq!(s.draft.input.cursor, CursorKind::Underline, "the radios wrap, as the reference's do");
    s.key(&Key { sym: 0x20, text: " ".into(), mods: Mods::default() });
    assert_eq!(s.draft.input.cursor, CursorKind::Block, "space goes to the next one");
    s.draft.input.cursor = CursorKind::Underline;
    assert_eq!(s.changes().last().map(|(k, v)| (*k, v.clone())), Some(("input.cursor", Some("\"underline\"".to_string()))));
    assert!(s.draft.input.autosuggest);
    s.sel = Row::Autosuggest.index();
    s.key(&key(0x20, false));
    assert!(!s.draft.input.autosuggest);
    assert!(s.changes().iter().any(|(k, v)| *k == "input.autosuggest" && v.as_deref() == Some("false")));
}

#[test]
fn the_windows_page_sets_where_the_list_lives_and_whether_the_panel_shows() {
    let mut s = open();
    s.set_page(Page::Windows);
    s.draft.windows.side = false;
    s.choose(Row::Tabs, 1);
    assert_eq!((s.draft.windows.tabs, s.draft.windows.side), (TabsPos::Right, true), "picking a side shows the panel");
    s.choose(Row::Tabs, 2);
    assert_eq!(s.draft.windows.tabs, TabsPos::Top);
    assert!(s.draft.windows.side, "top keeps what it was");
    assert!(s.inert(Row::Side) && s.inert(Row::SideW), "with the tabs at the top there is no panel to configure");
    let (tx, tw) = s.track();
    assert_eq!(hit_at(&s, tx + tw / 2, mid(&s, Row::SideW)), Hit::Panel);
    s.choose(Row::Tabs, 0);
    assert!(!s.inert(Row::SideW));
    let (cx, y) = (s.ctrl_x(), mid(&s, Row::Side));
    assert_eq!(click(&mut s, cx + 10, y), Effect::Apply);
    assert!(!s.draft.windows.side);
    let (tx, tw) = s.track();
    let y = mid(&s, Row::SideW);
    click(&mut s, tx + tw - 7, y);
    assert_eq!(s.draft.windows.side_w, 320);
    s.release();
    s.sel = Row::Language.index();
    s.key(&key(sym::RIGHT, false));
    assert_eq!(s.draft.lang, i18n::Setting::En);
    assert!(s.changes().iter().any(|(k, v)| *k == "ui.language" && v.as_deref() == Some("\"en\"")));
    s.key(&key(sym::LEFT, false));
    assert!(s.changes().iter().all(|(k, _)| *k != "ui.language"));
}

#[test]
fn blur_is_a_switch_apart_from_opacity() {
    let mut s = Settings::new(&FontCfg::default(), 0.88, vec![]).with_blur(false, true);
    assert!(s.changes().is_empty());
    s.sel = Row::Blur.index();
    assert_eq!(s.key(&key(0x20, false)), Effect::Apply);
    assert!(s.draft.blur);
    assert_eq!(s.draft.opacity, 0.88);
    assert_eq!(s.changes(), vec![("window.blur", Some("true".to_string()))]);
    let (cx, y) = (s.ctrl_x(), mid(&s, Row::Blur));
    assert_eq!(click(&mut s, cx + 10, y), Effect::Apply);
    assert!(!s.draft.blur);
    assert!(s.changes().is_empty(), "back to what it opened with");
    s.key(&key(sym::RIGHT, false));
    assert!(s.draft.blur);
    s.sel = Row::Opacity.index();
    s.key(&key(sym::LEFT, false));
    assert!(s.draft.blur, "opacity does not touch blur");
    s.defaults();
    assert!(!s.draft.blur);
    let (w, h) = (400usize, 600usize);
    let frame = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    let yes = Settings::new(&FontCfg::default(), 0.88, vec![]).with_blur(true, true);
    let no = Settings::new(&FontCfg::default(), 0.88, vec![]).with_blur(true, false);
    assert_ne!(frame(&yes), frame(&no));
}

fn centre(s: &Settings, c: Chip) -> (i32, i32) {
    let (x, y, w, h) = s.slot_rect(s.slots().iter().position(|&x| x == c).unwrap());
    (x + w / 2, s.body_y(y + h / 2))
}

fn drag(s: &mut Settings, from: (i32, i32), to: (i32, i32)) {
    click(s, from.0, from.1);
    for step in 1..=8 {
        move_to(s, from.0 + (to.0 - from.0) * step / 8, from.1 + (to.1 - from.1) * step / 8);
    }
    s.release();
}

#[test]
fn the_chips_are_a_grid_of_two_columns_and_each_is_found_where_it_is_drawn() {
    let s = on_chips_page();
    for (i, c) in s.slots().into_iter().enumerate() {
        let (x, y, w, h) = s.slot_rect(i);
        assert!(x >= s.ctrl_x() && x + w <= s.ctrl_x() + s.ctrl_w(), "{c:?}");
        assert_eq!((x - s.ctrl_x() > 0), i % 2 == 1);
        assert_eq!(hit_at(&s, x + w / 2, s.body_y(y + h / 2)), Hit::Chip(c));
    }
    let mut t = open();
    t.set_page(Page::Input);
    let (x, y, w, h) = t.slot_rect(0);
    assert_eq!(hit_at(&t, x + w / 2, t.body_y(y + h / 2)), Hit::Panel);
}

#[test]
fn a_click_on_a_chip_switches_it_off_and_back_at_the_end() {
    let mut s = on_chips_page();
    assert_eq!(s.draft.input.chips, Chip::ALL);
    let c = centre(&s, Chip::Dir);
    assert_eq!(click(&mut s, c.0, c.1), Effect::Redraw);
    assert_eq!(s.draft.input.chips, Chip::ALL);
    assert_eq!(s.release(), Effect::Apply);
    assert!(s.settled(), "a click is over once it is let go");
    assert!(!s.draft.input.chips.contains(&Chip::Dir));
    assert_eq!(*s.slots().last().unwrap(), Chip::Dir);
    assert_eq!(s.chip_sel, Chip::COUNT - 1, "the cursor follows the chip");
    let c = centre(&s, Chip::Dir);
    click(&mut s, c.0, c.1);
    s.release();
    assert_eq!(s.draft.input.chips.last(), Some(&Chip::Dir));
}

#[test]
fn dragging_a_chip_moves_it_to_the_slot_under_the_pointer() {
    let mut s = on_chips_page();
    let (from, to) = (centre(&s, Chip::Time), centre(&s, Chip::Host));
    click(&mut s, from.0, from.1);
    assert!(s.settled(), "a press that has not moved is not a drag yet");
    for step in 1..=8 {
        move_to(&mut s, from.0 + (to.0 - from.0) * step / 8, from.1 + (to.1 - from.1) * step / 8);
    }
    assert!(!s.settled(), "while it is held nothing is written");
    assert_eq!(s.release(), Effect::Settled);
    assert_eq!(s.draft.input.chips, [Chip::User, Chip::Env, Chip::Pyenv, Chip::Host, Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes, Chip::Kube]);
    assert_eq!(s.chip_sel, 4);
    let (from, to) = (centre(&s, Chip::Time), centre(&s, Chip::User));
    drag(&mut s, from, to);
    assert_eq!(s.draft.input.chips[0], Chip::Time);
    assert!(s.changes().is_empty(), "the default order again: nothing to save");
    let (from, to) = (centre(&s, Chip::Kube), centre(&s, Chip::User));
    drag(&mut s, from, to);
    let c = s.changes();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].0, "input.chips");
    assert!(c[0].1.as_deref().unwrap().starts_with("[\"time\", \"kube\", \"user\""), "{:?}", c[0].1);
}

#[test]
fn a_small_wobble_is_still_a_click_and_the_drag_survives_leaving_the_grid() {
    let mut s = on_chips_page();
    let c = centre(&s, Chip::Env);
    click(&mut s, c.0, c.1);
    assert_eq!(move_to(&mut s, c.0 + 2, c.1 + 1), Effect::None, "inside the slop nothing moves");
    s.release();
    assert!(!s.draft.input.chips.contains(&Chip::Env));
    let mut s = on_chips_page();
    for c in [Chip::Kube, Chip::Changes] {
        let at = centre(&s, c);
        click(&mut s, at.0, at.1);
        s.release();
    }
    let c = centre(&s, Chip::Time);
    drag(&mut s, c, (Dock::PANEL_W + 40, 520));
    assert!(!s.draft.input.chips.contains(&Chip::Time));
    assert_eq!(s.draft.input.chips.len(), Chip::COUNT - 3);
    let slot = s.slots().iter().position(|&x| x == Chip::Dir).unwrap();
    let (c, to) = (centre(&s, Chip::Time), centre(&s, Chip::Dir));
    drag(&mut s, c, to);
    assert_eq!(s.draft.input.chips.iter().position(|&x| x == Chip::Time), Some(slot), "{:?}", s.draft.input.chips);
    assert!(s.chip_drag.is_none(), "the press that started a drag is over");
}

#[test]
fn alt_and_the_arrows_move_the_chip_the_cursor_is_on() {
    let mut s = on_chips_page();
    s.sel = Row::Chips.index();
    s.key(&key(sym::RIGHT, false));
    assert_eq!(s.key(&alt(sym::RIGHT)), Effect::Apply);
    assert_eq!(&s.draft.input.chips[..3], [Chip::Time, Chip::Env, Chip::User]);
    assert_eq!(s.chip_sel, 2, "the cursor goes with the chip");
    s.key(&alt(sym::LEFT));
    s.key(&alt(sym::LEFT));
    assert_eq!(s.draft.input.chips[0], Chip::User);
    assert_eq!(s.key(&alt(sym::LEFT)), Effect::None, "it stops at the front");
    s.chip_sel = Chip::COUNT - 1;
    s.toggle_chip(s.slots()[Chip::COUNT - 1]);
    let kept = s.draft.input.chips.clone();
    s.chip_sel = Chip::COUNT - 1;
    assert_eq!(s.key(&alt(sym::LEFT)), Effect::None);
    assert_eq!(s.draft.input.chips, kept);
}

#[test]
fn the_chip_cursor_moves_with_the_arrows_and_space_flips_the_chip() {
    let mut s = on_chips_page();
    s.sel = Row::Chips.index();
    s.key(&key(sym::RIGHT, false));
    s.key(&key(sym::RIGHT, false));
    assert_eq!(s.chip_sel, 2);
    assert_eq!(s.key(&Key { sym: 0x20, text: " ".into(), mods: Mods::default() }), Effect::Apply);
    assert!(!s.draft.input.chips.contains(&Chip::Env));
    assert_eq!(s.chip_sel, Chip::COUNT - 1, "the chip went to the off part of the grid, the cursor with it");
    s.key(&key(sym::RIGHT, false));
    assert_eq!(s.chip_sel, 0, "wraps");
}

#[test]
fn the_order_survives_changing_page_and_coming_back() {
    let mut s = on_chips_page();
    let (from, to) = (centre(&s, Chip::Kube), centre(&s, Chip::Time));
    drag(&mut s, from, to);
    let order = s.draft.input.chips.clone();
    assert_eq!(order[0], Chip::Kube);
    s.set_page(Page::Font);
    s.set_page(Page::Input);
    s.key(&key(sym::PAGE_UP, false));
    s.key(&key(sym::PAGE_DOWN, false));
    assert_eq!(s.draft.input.chips, order);
    let t = Settings::new(&FontCfg::default(), 0.88, fams()).with_input(&InputCfg { chips: order.clone(), ..InputCfg::default() });
    assert_eq!(&t.slots()[..Chip::COUNT], &order[..], "reopened with that list, the grid shows it");
}

#[test]
fn a_change_asks_to_be_saved_only_when_nothing_is_in_the_middle_of_being_done() {
    let mut s = open();
    let (cx, y) = (s.ctrl_x(), mid(&s, Row::Bold));
    assert_eq!(click(&mut s, cx + 10, y), Effect::Apply);
    assert!(s.settled());
    let (tx, tw) = s.track();
    let y = mid(&s, Row::Weight);
    click(&mut s, tx + tw / 2, y);
    assert!(!s.settled());
    move_to(&mut s, tx + tw / 4, y);
    assert!(!s.settled());
    assert_eq!(s.release(), Effect::Settled);
    assert!(s.settled());
    s.sel = Row::Size.index();
    assert_eq!(s.key(&key(sym::RIGHT, false)), Effect::Apply);
    assert!(s.settled());
    type_all(&mut s, "2");
    assert!(!s.settled());
    s.key(&key(sym::RETURN, false));
    assert!(s.settled());
}

#[test]
fn the_wheel_scrolls_the_body_and_the_keyboard_brings_the_selected_row_into_view() {
    let mut s = on_chips_page();
    assert_eq!(s.scroll_by(-30), Effect::None, "already at the top");
    assert_eq!(s.scroll_by(WHEEL_PX), Effect::Redraw);
    assert_eq!(s.scroll, WHEEL_PX);
    assert_eq!(s.scroll_by(100_000), Effect::Redraw);
    assert_eq!(s.scroll, s.max_scroll());
    assert_eq!(s.scroll_by(1), Effect::None, "and at the bottom");
    s.sel = Row::Autosuggest.index();
    s.key(&key(sym::DOWN, false));
    assert_eq!((s.tabs_focus, s.scroll), (true, 0), "the tab bar is at the top");
    s.key(&key(sym::DOWN, false));
    assert_eq!((s.row(), s.scroll), (Row::Mode, 0));
    s.key(&key(sym::UP, false));
    s.key(&key(sym::UP, false));
    assert_eq!(s.row(), Row::Autosuggest);
    assert!(s.scroll > 0);
    s.scroll = 0;
    let c = centre(&s, Chip::Time);
    s.scroll = s.max_scroll();
    assert_ne!(hit_at(&s, c.0, c.1), Hit::Chip(Chip::Time));
    s.set_page(Page::Font);
    assert_eq!(s.scroll, 0);
    s.set_page(Page::Input);
    s.scroll_by(100_000);
    s.place((0, 0, 372, 900), false);
    assert_eq!(s.scroll, s.max_scroll());
}

#[test]
fn a_note_is_wrapped_and_its_words_are_told_apart() {
    let w = |s: &str, _: Mark| s.chars().count() as i32 * 10;
    let mut seen = Vec::new();
    let lines = flow("aaaa bbbb cccc", 90, &w, |t, _, x, l| seen.push((t.to_string(), x, l)));
    assert_eq!(lines, 2);
    assert_eq!(seen, [("aaaa".to_string(), 0, 0), ("bbbb".to_string(), 50, 0), ("cccc".to_string(), 0, 1)]);
    assert_eq!(flow("a\nb\n\nc", 500, &w, |_, _, _, _| {}), 3, "a blank line is not kept, only breaks before words");
    let t = tokens("Press [Alt] + [←] / `x y`.");
    let got: Vec<(&str, Mark, bool)> = t.iter().map(|t| (t.text, t.mark, t.space)).collect();
    assert_eq!(
        got,
        [("Press", Mark::Text, false), ("Alt", Mark::Key, true), ("+", Mark::Text, true), ("←", Mark::Key, true), ("/", Mark::Text, true), ("x y", Mark::Code, true), (".", Mark::Text, false)]
    );
    let s = open();
    assert!(s.note_lines(Str::NoteWindows) >= 3 && s.note_lines(Str::NoteInput) >= 4);
    let mut wide = open();
    wide.place((0, 0, 700, 570), false);
    assert!(wide.note_lines(Str::NoteWindows) < s.note_lines(Str::NoteWindows));
    assert!(s.mark_width("Alt", Mark::Key) > s.width("Alt", PX_KBD));
    assert!(s.mark_width("$", Mark::Code) > s.width("$", PX_CODE));
}

#[test]
fn the_panel_fades_in_and_a_hover_fades_between_looks() {
    let (w, h) = (400usize, 600usize);
    let frame = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    let mut s = open();
    assert!(!s.animating(), "a panel that is not asked to fade is just there");
    s.start_faded();
    assert!(s.animating());
    assert!(frame(&s).iter().all(|&p| p == 0), "fully faded out it draws nothing");
    let t0 = Instant::now();
    assert!(s.step(t0), "the first step only starts the clock");
    let half = frame(&s);
    assert!(s.step(t0 + Duration::from_millis(80)));
    assert_ne!(half, frame(&s));
    assert!(!s.step(t0 + Duration::from_millis(400)), "it ends, and then nothing asks for frames");
    assert_eq!(s.fade, 1.0);
    assert_eq!(frame(&s), frame(&open()), "faded in it is exactly the panel");

    let b = s.button_rect();
    let rest = frame(&s);
    move_to(&mut s, b.0 + 5, b.1 + 5);
    assert!(s.animating());
    assert_eq!(s.lit(&|h| h == Hit::Defaults), 0.0);
    assert_eq!(frame(&s), rest, "the first frame is still the old look");
    let t1 = Instant::now();
    s.step(t1);
    s.step(t1 + Duration::from_millis(60));
    let mid = s.lit(&|h| h == Hit::Defaults);
    assert!(mid > 0.3 && mid < 0.7, "{mid}");
    assert!(!s.step(t1 + Duration::from_millis(300)));
    assert_eq!(s.lit(&|h| h == Hit::Defaults), 1.0);
    move_to(&mut s, -5, -5);
    assert_eq!(s.lit(&|h| h == Hit::Defaults), 1.0, "still lit on the frame it is left");
    s.step(Instant::now());
    assert!(s.animating());
    let (tx, tw) = s.track();
    let y = mid_of(&s);
    move_to(&mut s, tx + 20, y);
    let t2 = Instant::now();
    s.step(t2);
    s.step(t2 + Duration::from_millis(500));
    assert!(!s.animating());
    move_to(&mut s, tx + tw - 20, y);
    assert!(!s.animating(), "the same slider: nothing to fade");
}

fn mid_of(s: &Settings) -> i32 {
    mid(s, Row::Size)
}

#[test]
fn the_keyboard_is_lit_only_while_the_panel_has_it() {
    let (w, h) = (400usize, 600usize);
    let frame = |s: &Settings| {
        let mut fb = vec![0u32; w * h];
        s.draw(&mut fb, w, h, (0, 0));
        fb
    };
    let mut s = open();
    s.sel = 1;
    let on = frame(&s);
    s.focus = false;
    assert_ne!(frame(&s), on, "the selected row's light goes with the focus");
    let c = s.close_rect();
    click(&mut s, c.0 + 2, c.1 + 2);
    assert!(s.focus);
}

#[test]
fn the_cross_and_escape_close_the_panel() {
    let mut s = open();
    let c = s.close_rect();
    assert_eq!(click(&mut s, c.0 + 4, c.1 + 4), Effect::Close);
    assert_eq!(s.key(&key(sym::ESCAPE, false)), Effect::Close);
}
