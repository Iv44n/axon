use super::*;
use crate::platform::Mods;

const G: Geo = Geo { w: 1000, h: 640, square: false };

fn rows(n: usize) -> Vec<WinRow> {
    (0..n).map(|i| WinRow { id: 10 + i as u64, title: format!("win{i}"), place: "~/lab/apps/axon".into(), group: (i == 1).then(|| ("old".to_string(), 1)) }).collect()
}

fn init(n: usize, picked: &[u64], taken: &[&str]) -> Init {
    Init { edit: None, name: "axon".into(), color: 0, wins: rows(n), picked: picked.to_vec(), taken: taken.iter().map(|s| s.to_string()).collect() }
}

fn dialog(n: usize, picked: &[u64], taken: &[&str]) -> (GroupDialog, Answer) {
    let out = Answer::default();
    (GroupDialog::new(init(n, picked, taken), out.clone()), out)
}

fn edit_dialog() -> (GroupDialog, Answer) {
    let out = Answer::default();
    (GroupDialog::new(Init { edit: Some(5), name: "docs".into(), color: 3, wins: rows(4), picked: vec![], taken: vec!["api".into()] }, out.clone()), out)
}

fn key(sym: u32) -> Key {
    Key { sym, ..Key::default() }
}

fn shift_tab() -> Key {
    Key { sym: sym::ISO_LEFT_TAB, mods: Mods { shift: true, ..Mods::default() }, ..Key::default() }
}

fn typed(s: &str) -> Key {
    Key { sym: s.chars().next().unwrap() as u32, text: s.into(), ..Key::default() }
}

fn click(x: i32, y: i32, pressed: bool) -> Click {
    Click { x: x as f32, y: y as f32, pressed, time: 1000 }
}

fn lay(d: &GroupDialog, t: &Text) -> Lay {
    d.lay(d.frame().rect(G), t)
}

#[test]
fn the_cards_height_is_the_references_with_and_without_the_windows_and_the_error_line() {
    let (d, _) = dialog(5, &[10], &[]);
    assert_eq!(d.natural_h(), 2 + 43 + 463 + 63);
    assert_eq!(d.natural_h(), 571);
    let (e, _) = edit_dialog();
    assert_eq!(e.natural_h(), 266, "the reference's 265.6 px: only the name and the colour");
    assert_eq!(d.with_error(FormError::NameEmpty).natural_h(), 571 + 21);
}

#[test]
fn a_card_taller_than_the_window_scrolls_its_body_and_keeps_the_head_and_the_footer() {
    let (d, _) = dialog(5, &[10], &[]);
    let card = d.frame().rect(Geo { w: 1000, h: 480, square: false });
    assert!(card.3 < d.natural_h(), "{card:?}");
    let max = d.max_scroll(card.3);
    assert_eq!(max, d.plan(d.bh(card.3)).total - (card.3 - 2 - 43 - 63));
    assert_eq!(d.bh(card.3), MEMBERS_MIN, "the list gave up all it could first");
    assert!(max > 0);
    assert_eq!(d.max_scroll(d.natural_h()), 0);
    let t = Text::load();
    let g = Geo { w: 1000, h: 480, square: false };
    let cx = Cx { g, text: &t };
    let mut d = d;
    for _ in 0..3 {
        d.key(&key(sym::TAB), &cx);
    }
    assert_eq!(d.zone, Zone::Templates);
    assert_eq!(d.scroll, d.max_scroll(card.3), "the templates are at the bottom of the body");
    d.key(&shift_tab(), &cx);
    d.key(&shift_tab(), &cx);
    d.key(&shift_tab(), &cx);
    assert_eq!((d.zone, d.scroll), (Zone::Name, 0), "and the name brings the top back");
}

#[test]
fn a_window_a_little_too_short_makes_the_windows_list_shorter_before_the_body_has_to_scroll() {
    let (d, _) = dialog(9, &[10], &[]);
    let card = d.frame().rect(Geo { w: 900, h: 620, square: false });
    assert_eq!(card.3, 620 - 16 - 48);
    assert_eq!(d.bh(card.3), 150 - (571 - 556), "the list gives the missing 15 px");
    assert_eq!(d.max_scroll(card.3), 0, "and the body has nothing to scroll");
    assert_eq!(d.bh(d.natural_h()), 150, "with room it is the reference's 150");
    let (e, _) = edit_dialog();
    assert_eq!(e.bh(100), 150);
    let d = d.with_error(FormError::NameEmpty);
    assert_eq!(d.bh(card.3), 150 - (592 - 556));
    let t = Text::load();
    let l = d.lay(card, &t);
    let m = l.members.unwrap();
    assert_eq!(m.3, d.bh(card.3));
    assert!(inside(l.body, (m.0 + 20) as f32, (m.1 + 10) as f32));
    assert!(m.1 + m.3 <= l.body.1 + l.body.3, "the whole box is in the body's viewport");
}

#[test]
fn a_new_group_opens_with_the_name_selected_and_the_window_ticked_or_one_new_window() {
    let (d, _) = dialog(3, &[11], &[]);
    assert_eq!((d.name(), d.members(), d.template()), ("axon", vec![11], Template::None));
    assert_eq!(d.name.selection(), Some((0, 4)), "the name is selected, to be typed over");
    assert_eq!(d.zone, Zone::Name);
    let (d, _) = dialog(3, &[], &[]);
    assert_eq!((d.members(), d.template(), d.total()), (vec![], Template::One, 1));
    let (e, _) = edit_dialog();
    assert_eq!((e.template(), e.color(), e.name()), (Template::None, 3, "docs"));
}

#[test]
fn enter_with_an_empty_name_says_so_and_typing_takes_it_back() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, out) = dialog(3, &[10], &[]);
    d.key(&key(sym::BACKSPACE), &cx);
    assert_eq!(d.name(), "");
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Redraw);
    assert_eq!(d.error(), Some(FormError::NameEmpty));
    assert!(out.borrow().is_none(), "nothing was submitted");
    assert!(d.natural_h() > 571, "the error line takes room");
    assert_eq!(d.key(&typed("a"), &cx), Out::Redraw);
    assert_eq!(d.error(), None, "the line goes when the name changes");
}

#[test]
fn a_name_another_group_has_is_refused_in_any_case_and_an_empty_group_too() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, out) = dialog(3, &[10], &["AXON"]);
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Redraw);
    assert_eq!(d.error(), Some(FormError::NameTaken));
    assert_eq!(d.zone, Zone::Name, "the name is where to fix it");
    let (mut d, _) = dialog(3, &[10], &[]);
    d.key(&key(sym::TAB), &cx);
    d.key(&key(sym::TAB), &cx);
    assert_eq!(d.zone, Zone::Members);
    d.key(&key(sym::SPACE), &cx);
    assert!(d.members().is_empty());
    d.template = Template::None;
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Redraw);
    assert_eq!(d.error(), Some(FormError::NothingChosen));
    assert_eq!(d.zone, Zone::Members);
    d.key(&key(sym::SPACE), &cx);
    assert_eq!(d.error(), None, "ticking a window takes the line back");
    assert!(out.borrow().is_none());
}

#[test]
fn a_valid_form_is_left_in_the_shared_cell_and_runs_the_command() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, out) = dialog(4, &[10, 12], &["docs"]);
    d.key(&key(sym::TAB), &cx);
    d.key(&key(sym::RIGHT), &cx);
    d.key(&key(sym::RIGHT), &cx);
    d.key(&key(sym::TAB), &cx);
    d.key(&key(sym::TAB), &cx);
    assert_eq!(d.zone, Zone::Templates);
    d.key(&key(sym::RIGHT), &cx);
    d.key(&key(sym::RIGHT), &cx);
    assert_eq!(d.template(), Template::Dev);
    assert_eq!(d.total(), 2 + 3, "two windows ticked, three of the template");
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Run(CMD_SUBMIT));
    assert_eq!(out.borrow().clone(), Some(Submit { edit: None, name: "axon".into(), color: 2, members: vec![10, 12], template: Template::Dev }));
}

#[test]
fn tab_goes_round_the_zones_and_skips_the_windows_and_templates_when_editing() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, _) = dialog(3, &[10], &[]);
    let mut seen = vec![d.zone];
    for _ in 0..6 {
        d.key(&key(sym::TAB), &cx);
        seen.push(d.zone);
    }
    assert_eq!(seen, [Zone::Name, Zone::Colors, Zone::Members, Zone::Templates, Zone::Cancel, Zone::Create, Zone::Name]);
    d.key(&shift_tab(), &cx);
    assert_eq!(d.zone, Zone::Create, "Shift+Tab goes back");
    let (mut e, _) = edit_dialog();
    let mut seen = vec![e.zone];
    for _ in 0..4 {
        e.key(&key(sym::TAB), &cx);
        seen.push(e.zone);
    }
    assert_eq!(seen, [Zone::Name, Zone::Colors, Zone::Cancel, Zone::Create, Zone::Name]);
}

#[test]
fn enter_on_cancel_closes_and_enter_elsewhere_submits_and_space_works_the_buttons_too() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, _) = dialog(2, &[10], &[]);
    d.zone = Zone::Cancel;
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Close);
    assert_eq!(d.key(&key(sym::SPACE), &cx), Out::Close);
    d.zone = Zone::Create;
    assert_eq!(d.key(&key(sym::SPACE), &cx), Out::Run(CMD_SUBMIT));
    d.zone = Zone::Colors;
    assert_eq!(d.key(&key(sym::RETURN), &cx), Out::Run(CMD_SUBMIT));
}

#[test]
fn the_colours_wrap_and_the_windows_list_keeps_its_cursor_inside_and_scrolls_with_it() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, _) = dialog(9, &[10], &[]);
    d.zone = Zone::Colors;
    d.key(&key(sym::LEFT), &cx);
    assert_eq!(d.color(), 7, "left of the first is the last");
    d.key(&key(sym::RIGHT), &cx);
    assert_eq!(d.color(), 0);
    d.zone = Zone::Members;
    assert!(d.overflows(MEMBERS_BOX), "nine rows do not fit 4 and a bit");
    d.key(&key(sym::UP), &cx);
    assert_eq!(d.cursor, 0, "no wrapping in the list");
    for _ in 0..20 {
        d.key(&key(sym::DOWN), &cx);
    }
    assert_eq!(d.cursor, 8);
    assert_eq!(d.list_scroll, d.list_max(MEMBERS_BOX), "the last row is in view");
    d.key(&key(sym::HOME), &cx);
    assert_eq!((d.cursor, d.list_scroll), (0, 0));
    d.key(&key(sym::END), &cx);
    assert_eq!(d.cursor, 8);
    d.key(&key(sym::SPACE), &cx);
    assert!(d.members().contains(&18));
    d.key(&key(sym::SPACE), &cx);
    assert!(!d.members().contains(&18));
}

#[test]
fn clicking_ticks_a_window_picks_a_colour_and_a_template_and_the_buttons_act_on_release() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, out) = dialog(4, &[10], &[]);
    let l = lay(&d, &t);
    let m = l.members.unwrap();
    let r = d.member_rect(m, 2);
    assert_eq!(d.button(click(r.0 + 40, r.1 + 5, true), &cx), Out::Redraw);
    assert!(d.members().contains(&12));
    assert_eq!(d.zone, Zone::Members);
    let s = GroupDialog::swatch(&l, 4);
    d.button(click(s.0 + 5, s.1 + 5, true), &cx);
    assert_eq!(d.color(), 4);
    let tp = l.tpls[2];
    d.button(click(tp.0 + 5, tp.1 + 5, true), &cx);
    assert_eq!(d.template(), Template::Dev);
    let c = l.cancel;
    assert_eq!(d.button(click(c.0 + 5, c.1 + 5, true), &cx), Out::Redraw);
    assert_eq!(d.button(click(c.0 + 5, c.1 + 5, false), &cx), Out::Close);
    d.button(click(c.0 + 5, c.1 + 5, true), &cx);
    assert_eq!(d.button(click(l.create.0 + 5, l.create.1 + 5, false), &cx), Out::None);
    let c = l.create;
    d.button(click(c.0 + 5, c.1 + 5, true), &cx);
    assert_eq!(d.button(click(c.0 + 5, c.1 + 5, false), &cx), Out::Run(CMD_SUBMIT));
    let s = out.borrow().clone().unwrap();
    assert_eq!((s.members, s.color, s.template), (vec![10, 12], 4, Template::Dev));
}

#[test]
fn a_click_in_the_name_puts_the_caret_there_and_what_is_outside_the_card_is_not_the_dialogs() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut d, _) = dialog(2, &[10], &[]);
    let l = lay(&d, &t);
    d.zone = Zone::Colors;
    d.button(click(l.name.0 + 200, l.name.1 + 18, true), &cx);
    assert_eq!(d.zone, Zone::Name);
    assert_eq!(d.name.caret(), 4, "past the end of 'axon'");
    assert_eq!(d.name.selection(), None);
    d.button(click(l.name.0 + 200, l.name.1 + 18, false), &cx);
    assert!(!d.name.dragging());
    let card = d.frame().rect(G);
    assert!(d.contains((card.0 + 5) as f32, (card.1 + 5) as f32, &cx));
    assert!(!d.contains(5.0, 100.0, &cx), "the scrim");
    assert_eq!(d.cursor(l.name.0 as f32 + 5.0, l.name.1 as f32 + 5.0, &cx), Cursor::Text);
    let s = GroupDialog::swatch(&l, 0);
    assert_eq!(d.cursor((s.0 + 3) as f32, (s.1 + 3) as f32, &cx), Cursor::Pointer);
    assert_eq!(d.cursor((card.0 + 3) as f32, (card.1 + 3) as f32, &cx), Cursor::Default);
}

#[test]
fn the_wheel_scrolls_the_windows_list_over_it_and_the_body_elsewhere() {
    let t = Text::load();
    let g = Geo { w: 1000, h: 480, square: false };
    let cx = Cx { g, text: &t };
    let (mut d, _) = dialog(9, &[10], &[]);
    let l = d.lay(d.frame().rect(g), &t);
    let m = l.members.unwrap();
    assert_eq!(d.scroll(48.0, (m.0 + 20) as f32, (m.1 + 20) as f32, &cx), Out::Redraw);
    assert_eq!((d.list_scroll, d.scroll), (48, 0));
    assert_eq!(d.scroll(10_000.0, (m.0 + 20) as f32, (m.1 + 20) as f32, &cx), Out::Redraw);
    assert_eq!(d.list_scroll, d.list_max(m.3), "clamped to the end");
    assert_eq!(d.scroll(10.0, (m.0 + 20) as f32, (m.1 + 20) as f32, &cx), Out::None);
    assert_eq!(d.scroll(30.0, (l.name.0 + 5) as f32, (l.name.1 + 5) as f32, &cx), Out::Redraw);
    assert_eq!(d.scroll, 30);
    assert_eq!(d.scroll(-100.0, (l.name.0 + 5) as f32, (l.name.1 + 5) as f32, &cx), Out::Redraw);
    assert_eq!(d.scroll, 0);
}

#[test]
fn editing_a_group_keeps_the_members_out_and_submits_only_the_name_and_the_colour() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    let (mut e, out) = edit_dialog();
    e.name.set("api");
    assert_eq!(e.key(&key(sym::RETURN), &cx), Out::Redraw, "api is another group's");
    assert_eq!(e.error(), Some(FormError::NameTaken));
    e.name.set("docs 2");
    e.key(&typed("x"), &cx);
    assert_eq!(e.key(&key(sym::RETURN), &cx), Out::Run(CMD_SUBMIT));
    assert_eq!(out.borrow().clone(), Some(Submit { edit: Some(5), name: "docs 2x".into(), color: 3, members: vec![], template: Template::None }));
    let (mut e, _) = edit_dialog();
    assert_eq!(e.key(&key(sym::RETURN), &cx), Out::Run(CMD_SUBMIT));
    assert!(e.lay(e.frame().rect(G), &t).members.is_none());
}

#[test]
fn a_hint_is_broken_in_two_lines_at_a_space_and_never_overflows() {
    let w = |s: &str| s.chars().count() as i32 * 6;
    assert_eq!(wrap2("An empty terminal", 120, &w), ["An empty terminal", ""]);
    assert_eq!(wrap2("Only the chosen windows", 120, &w), ["Only the chosen", "windows"]);
    assert_eq!(wrap2("Solo las ventanas elegidas", 120, &w), ["Solo las ventanas", "elegidas"]);
    let [a, b] = wrap2("one two three four five six seven eight nine", 100, &w);
    assert!(w(&a) <= 100 && w(&b) <= 100, "{a:?} {b:?}");
    assert!(b.ends_with('…'));
    let [a, b] = wrap2("supercalifragilisticexpialidocious", 60, &w);
    assert!(w(&a) <= 60 && b.is_empty(), "{a:?}");
}

#[test]
fn the_dialog_paints_in_both_modes_and_fades_in_from_nothing() {
    let t = Text::load();
    let cx = Cx { g: G, text: &t };
    for (d, _) in [dialog(9, &[10], &[]), edit_dialog()] {
        let mut d = d;
        let mut fb = vec![0u32; 1000 * 640];
        let mut p = Paint { fb: &mut fb, w: 1000, h: 640, ox: 0, oy: 0, fade: 1.0 };
        d.draw(&mut p, &cx);
        assert!(fb.iter().all(|&px| px == 0), "the first frame is the invisible one");
        let t0 = Instant::now();
        assert!(d.step(t0));
        assert!(d.step(t0 + std::time::Duration::from_millis(60)));
        assert!(!d.step(t0 + std::time::Duration::from_millis(500)), "at rest nothing asks for a frame");
        let mut p = Paint { fb: &mut fb, w: 1000, h: 640, ox: 0, oy: 0, fade: 1.0 };
        d.draw(&mut p, &cx);
        assert!(fb.iter().filter(|&&px| px != 0).count() > 20_000);
    }
}
