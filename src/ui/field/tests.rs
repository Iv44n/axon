use super::*;
use crate::platform::Mods;

fn key(sym: u32) -> Key {
    Key { sym, ..Key::default() }
}

fn with(sym: u32, shift: bool, ctrl: bool, alt: bool) -> Key {
    Key { sym, mods: Mods { shift, ctrl, alt }, ..Key::default() }
}

fn typed(f: &mut Field, s: &str) {
    for c in s.chars() {
        f.key(&Key { sym: c as u32, text: c.to_string(), ..Key::default() });
    }
}

fn field(s: &str) -> Field {
    Field::new(0, "type here").with_text(s)
}

fn w8(s: &str) -> i32 {
    s.chars().count() as i32 * 8
}

#[test]
fn typing_puts_text_at_the_caret_and_a_new_field_is_empty_with_its_placeholder() {
    let mut f = Field::new(0, "p. ej. arcton");
    assert!(f.is_empty() && f.placeholder() == "p. ej. arcton");
    typed(&mut f, "helo");
    assert_eq!((f.text(), f.caret()), ("helo", 4));
    f.key(&key(sym::LEFT));
    f.key(&key(sym::LEFT));
    typed(&mut f, "l");
    assert_eq!((f.text(), f.caret()), ("hello", 3));
    assert_eq!(f.selection(), None);
}

#[test]
fn the_arrows_home_and_end_move_the_caret_and_stop_at_the_ends() {
    let mut f = field("abc");
    assert_eq!(f.key(&key(sym::RIGHT)), Edit::Same, "already at the end");
    assert_eq!(f.key(&key(sym::LEFT)), Edit::Moved);
    assert_eq!(f.caret(), 2);
    assert_eq!(f.key(&key(sym::HOME)), Edit::Moved);
    assert_eq!(f.key(&key(sym::LEFT)), Edit::Same, "already at the start");
    assert_eq!(f.key(&key(sym::END)), Edit::Moved);
    assert_eq!(f.caret(), 3);
}

#[test]
fn shift_extends_the_selection_and_an_arrow_without_it_collapses_to_the_side() {
    let mut f = field("hello");
    f.key(&with(sym::LEFT, true, false, false));
    f.key(&with(sym::LEFT, true, false, false));
    assert_eq!((f.selection(), f.selected()), (Some((3, 5)), "lo"));
    f.key(&with(sym::HOME, true, false, false));
    assert_eq!(f.selected(), "hello");
    f.key(&key(sym::LEFT));
    assert_eq!((f.caret(), f.selection()), (0, None));
    f.key(&with(sym::END, true, false, false));
    f.key(&key(sym::RIGHT));
    assert_eq!((f.caret(), f.selection()), (5, None));
}

#[test]
fn typing_over_a_selection_replaces_it_and_backspace_deletes_it() {
    let mut f = field("hello world");
    f.key(&with(sym::HOME, true, false, false));
    typed(&mut f, "x");
    assert_eq!(f.text(), "x");
    let mut f = field("hello world");
    f.key(&with(sym::LEFT, true, true, false));
    assert_eq!(f.selected(), "world");
    assert_eq!(f.key(&key(sym::BACKSPACE)), Edit::Changed);
    assert_eq!((f.text(), f.caret()), ("hello ", 6));
}

#[test]
fn backspace_and_delete_remove_one_character_and_ctrl_removes_a_word() {
    let mut f = field("one two three");
    f.key(&key(sym::BACKSPACE));
    assert_eq!(f.text(), "one two thre");
    f.key(&with(sym::BACKSPACE, false, true, false));
    assert_eq!(f.text(), "one two ");
    f.key(&with(sym::BACKSPACE, false, true, false));
    assert_eq!(f.text(), "one ");
    f.key(&key(sym::HOME));
    assert_eq!(f.key(&key(sym::BACKSPACE)), Edit::Same, "nothing before the caret");
    f.key(&key(sym::DELETE));
    assert_eq!(f.text(), "ne ");
    f.key(&with(sym::DELETE, false, true, false));
    assert_eq!(f.text(), " ");
    f.key(&key(sym::END));
    assert_eq!(f.key(&key(sym::DELETE)), Edit::Same);
}

#[test]
fn ctrl_arrows_jump_over_words_and_punctuation() {
    let mut f = field("foo.bar baz");
    f.key(&with(sym::LEFT, false, true, false));
    assert_eq!(f.caret(), 8);
    f.key(&with(sym::LEFT, false, true, false));
    assert_eq!(f.caret(), 4);
    f.key(&with(sym::RIGHT, false, true, false));
    assert_eq!(f.caret(), 7);
    f.key(&with(sym::HOME, false, false, false));
    f.key(&with(sym::RIGHT, false, true, false));
    assert_eq!(f.caret(), 3);
}

#[test]
fn ctrl_a_selects_everything_and_ctrl_v_asks_for_the_clipboard() {
    let mut f = field("abc");
    assert_eq!(f.key(&with(0x61, false, true, false)), Edit::Moved);
    assert_eq!(f.selected(), "abc");
    assert_eq!(f.key(&with(0x61, false, true, false)), Edit::Same);
    assert_eq!(f.key(&with(0x76, false, true, false)), Edit::Paste);
    assert_eq!(f.key(&with(0x56, true, true, false)), Edit::Paste, "Ctrl+Shift+V too");
    assert_eq!(f.key(&with(sym::INSERT, true, false, false)), Edit::Paste);
    assert!(f.insert("xyz"));
    assert_eq!((f.text(), f.caret()), ("xyz", 3));
}

#[test]
fn copy_and_cut_give_the_selected_text_and_do_nothing_without_one() {
    let mut f = field("hello world");
    assert_eq!(f.key(&with(0x63, false, true, false)), Edit::Same);
    f.key(&with(sym::LEFT, true, true, false));
    assert_eq!(f.key(&with(0x63, false, true, false)), Edit::Copy("world".into()));
    assert_eq!(f.text(), "hello world");
    assert_eq!(f.key(&with(0x78, false, true, false)), Edit::Cut("world".into()));
    assert_eq!(f.text(), "hello ");
}

#[test]
fn a_pasted_text_is_one_line_and_clean() {
    let mut f = Field::new(0, "");
    f.insert("ls -la\r\ncd /tmp\n\n\x1b[31mred\x07");
    assert_eq!(f.text(), "ls -la cd /tmp [31mred");
    let mut f = Field::new(0, "");
    assert!(!f.insert("\x07\x1b"), "only control characters: nothing to insert");
}

#[test]
fn a_number_field_takes_only_digits_a_point_and_a_minus() {
    let mut f = Field::new(10, "").number();
    typed(&mut f, "-1a2.5x");
    assert_eq!(f.text(), "-12.5");
    assert!(f.insert(",3 4"), "a paste is filtered the same way");
    assert_eq!(f.text(), "-12.5,34");
    assert_eq!(f.key(&Key { sym: 0x7a, text: "z".into(), ..Key::default() }), Edit::Same);
    let any = Field::new(0, "").only(|c| c.is_ascii_uppercase());
    let mut any = any;
    typed(&mut any, "aBcD");
    assert_eq!(any.text(), "BD");
}

#[test]
fn the_longest_length_cuts_typing_and_pastes() {
    let mut f = Field::new(5, "");
    typed(&mut f, "abcdefg");
    assert_eq!(f.text(), "abcde");
    assert_eq!(f.key(&Key { sym: 0x7a, text: "z".into(), ..Key::default() }), Edit::Same);
    f.key(&with(sym::HOME, false, false, false));
    f.key(&with(sym::RIGHT, true, false, false));
    assert!(f.insert("XYZ"), "the selected character leaves room for one");
    assert_eq!(f.text(), "Xbcde", "five characters at most");
    let mut f = Field::new(3, "");
    f.insert("ñandú");
    assert_eq!(f.text(), "ñan");
}

#[test]
fn keys_that_are_not_the_fields_are_left_to_the_owner() {
    let mut f = field("abc");
    for s in [sym::RETURN, sym::TAB, sym::UP, sym::DOWN, sym::ESCAPE, sym::PAGE_UP, sym::F1] {
        assert_eq!(f.key(&key(s)), Edit::Ignored, "{s:#x}");
    }
    assert_eq!(f.key(&Key { sym: 0x6e, text: "n".into(), mods: Mods { alt: true, ..Mods::default() } }), Edit::Ignored);
    assert_eq!(f.key(&Key { sym: 0x6b, text: "\x0b".into(), mods: Mods { ctrl: true, ..Mods::default() } }), Edit::Ignored);
    assert_eq!(f.key(&Key { sym: sym::RETURN, text: "\r".into(), ..Key::default() }), Edit::Ignored);
    assert_eq!(f.text(), "abc");
}

#[test]
fn unicode_is_edited_by_character() {
    let mut f = field("añb😀");
    assert_eq!(f.caret(), 4);
    f.key(&key(sym::BACKSPACE));
    assert_eq!(f.text(), "añb");
    f.key(&key(sym::LEFT));
    f.key(&key(sym::LEFT));
    typed(&mut f, "é");
    assert_eq!(f.text(), "aéñb");
    f.key(&key(sym::DELETE));
    assert_eq!(f.text(), "aéb");
}

#[test]
fn set_replaces_the_text_with_the_caret_at_the_end() {
    let mut f = field("old");
    f.key(&with(sym::HOME, true, false, false));
    f.set("new text");
    assert_eq!((f.text(), f.caret(), f.selection()), ("new text", 8, None));
}

#[test]
fn a_double_click_selects_the_word_and_a_triple_click_everything() {
    let mut f = field("foo bar.baz");
    f.press(36, &w8, 2, false);
    assert_eq!(f.selected(), "bar");
    f.press(36, &w8, 3, false);
    assert_eq!(f.selected(), "foo bar.baz");
    f.press(2, &w8, 2, false);
    assert_eq!(f.selected(), "foo");
    f.press(26, &w8, 2, false);
    assert_eq!(f.selected(), " ");
}

#[test]
fn a_click_puts_the_caret_between_the_characters_nearest_to_it() {
    let mut f = field("hello");
    f.press(0, &w8, 1, false);
    assert_eq!(f.caret(), 0);
    f.press(11, &w8, 1, false);
    assert_eq!(f.caret(), 1, "11 is nearer 8 than 16");
    f.press(13, &w8, 1, false);
    assert_eq!(f.caret(), 2);
    f.press(500, &w8, 1, false);
    assert_eq!(f.caret(), 5, "past the end");
    f.press(-30, &w8, 1, false);
    assert_eq!(f.caret(), 0, "before the start");
}

#[test]
fn dragging_selects_from_where_the_press_was_and_shift_click_extends() {
    let mut f = field("hello world");
    f.press(16, &w8, 1, false);
    assert!(f.dragging());
    assert!(f.drag(60, &w8));
    assert_eq!(f.selected(), "llo wo");
    assert!(f.drag(0, &w8));
    assert_eq!(f.selected(), "he");
    f.release();
    assert!(!f.dragging());
    assert!(!f.drag(40, &w8), "a move with the button up does nothing");
    f.press(88, &w8, 1, true);
    assert_eq!(f.selection(), Some((2, 11)), "the anchor stayed where the last press left it");
}

#[test]
fn a_long_text_shows_its_end_up_to_the_caret() {
    let f = field("0123456789");
    let v = f.view(40, &w8);
    assert_eq!((v.scroll, v.caret), (42, 38));
    let mut f = f;
    f.key(&key(sym::HOME));
    assert_eq!(f.view(40, &w8), View { scroll: 0, caret: 0, sel: None });
    f.key(&with(sym::RIGHT, true, false, false));
    f.key(&with(sym::RIGHT, true, false, false));
    assert_eq!(f.view(40, &w8).sel, Some((0, 16)));
    assert_eq!(field("ab").view(100, &w8).scroll, 0);
}

#[test]
fn the_text_sits_where_each_look_puts_it() {
    let r = (100, 50, 300, H_BOX);
    let b = place(r, Look::Box);
    assert_eq!((b.tx, b.inner, b.cy), (113, 300 - 26, 50 + H_BOX / 2));
    let s = place((10, 10, 220, H_SEARCH), Look::Search);
    assert_eq!((s.tx, s.cy), (10 + 33, 10 + H_SEARCH / 2));
    let row = place((0, 0, 580, H_ROW), Look::Row);
    assert_eq!(row.tx, 42);
    assert!(row.px > b.px, "the palette's input is bigger");
}

#[test]
fn every_look_paints_the_placeholder_the_text_the_selection_and_the_caret() {
    let t = Text::load();
    let render = |f: &Field, look: Look, focused: bool| {
        let h = match look {
            Look::Box => H_BOX,
            Look::Search | Look::Find => H_SEARCH,
            Look::Row => H_ROW,
        };
        let mut fb = vec![0u32; 320 * 60];
        let mut p = Paint { fb: &mut fb, w: 320, h: 60, ox: 0, oy: 0, fade: 1.0 };
        paint(&mut p, &t, f, (10, 5, 300, h), look, focused);
        fb
    };
    for look in [Look::Box, Look::Search, Look::Find, Look::Row] {
        let empty = Field::new(0, "Search windows");
        let (idle, focused) = (render(&empty, look, false), render(&empty, look, true));
        assert!(idle.iter().any(|&p| p >> 24 != 0), "{look:?}: the placeholder is drawn");
        let diff = idle.iter().zip(&focused).filter(|(a, b)| a != b).count();
        assert!(diff > 10, "{look:?}: focus changes the picture ({diff})");
        let typed = field("hello");
        assert_ne!(render(&typed, look, true), focused, "{look:?}: text is drawn");
        let mut sel = field("hello");
        sel.select_all();
        assert_ne!(render(&sel, look, true), render(&typed, look, true), "{look:?}: a selection is drawn");
    }
}

#[test]
fn the_caret_is_solid_the_same_picture_on_every_frame() {
    let t = Text::load();
    let f = field("hello");
    let frame = || {
        let mut fb = vec![0u32; 320 * 60];
        let mut p = Paint { fb: &mut fb, w: 320, h: 60, ox: 0, oy: 0, fade: 1.0 };
        paint(&mut p, &t, &f, (10, 5, 300, H_BOX), Look::Box, true);
        fb
    };
    assert_eq!(frame(), frame(), "no blinking: nothing depends on time");
}

#[test]
fn text_longer_than_the_field_stays_inside_it() {
    let t = Text::load();
    let f = field(&"long text ".repeat(20));
    let mut fb = vec![0u32; 320 * 60];
    let mut p = Paint { fb: &mut fb, w: 320, h: 60, ox: 0, oy: 0, fade: 1.0 };
    paint(&mut p, &t, &f, (10, 5, 200, H_BOX), Look::Box, true);
    for y in 0..60 {
        for x in 215..320 {
            assert_eq!(fb[y * 320 + x], 0, "{x},{y}");
        }
    }
}
