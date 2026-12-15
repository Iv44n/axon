use std::{cell::RefCell, rc::Rc};

use super::*;
use crate::term::input::sym;

#[test]
fn the_frame_gives_back_what_the_overlays_painted_before_and_what_they_paint_now() {
    let (a, b) = (Extent::Part((10, 20, 30, 40)), Extent::Part((50, 10, 20, 20)));
    assert_eq!(Extent::Nothing.to_restore(Extent::Nothing), None);
    assert_eq!(Extent::Nothing.to_restore(a), None, "the first frame paints over a clean one");
    assert_eq!(a.to_restore(Extent::Nothing), Some(a), "a toast that went");
    assert_eq!(a.to_restore(b), Some(Extent::Part((10, 10, 60, 50))), "one that moved: both boxes");
    for (was, now) in [(Extent::Window, Extent::Window), (Extent::Window, Extent::Nothing), (a, Extent::Window), (Extent::Nothing, Extent::Window)] {
        assert_eq!(was.to_restore(now), Some(Extent::Window), "{was:?} {now:?}");
    }
}

#[test]
fn a_stack_paints_over_the_window_while_one_is_open_and_over_the_toast_alone_otherwise() {
    let g = Geo { w: 900, h: 620, square: false };
    let mut s = Stack::default();
    assert_eq!(s.extent(g), Extent::Nothing);
    s.toast("hi", None, 0, Instant::now());
    let Extent::Part((x, y, w, h)) = s.extent(g) else { panic!("a toast has a box") };
    assert!(x > 0 && x + w < g.w && y > TITLE_H as i32 && y + h <= g.h, "{:?}", (x, y, w, h));
    s.open(7, Box::new(Probe { log: Rc::default(), on_key: Out::None, card: (0, 0, 1, 1), esc: false }));
    assert_eq!(s.extent(g), Extent::Window);
}

const G: Geo = Geo { w: 900, h: 620, square: false };

#[test]
fn text_is_cut_with_an_ellipsis_to_fit() {
    let w = |s: &str| s.chars().count() as i32 * 8;
    assert_eq!(fit("short", 100, w), "short");
    assert_eq!(fit("a very long title", 80, w), "a very lo…");
    assert!(w(&fit("a very long title", 80, w)) <= 80);
    assert_eq!(fit("abc", 8, w), "…");
    assert_eq!(fit("", 0, w), "");
    for max in 0..200 {
        let slow = {
            let mut out = String::new();
            for c in "a very long title with ünïcode".chars() {
                out.push(c);
                if w(&out) + w("…") > max {
                    out.pop();
                    break;
                }
            }
            out.push('…');
            out
        };
        let got = fit("a very long title with ünïcode", max, w);
        if w("a very long title with ünïcode") > max {
            assert_eq!(got, slow, "max {max}");
        }
    }
}

#[test]
fn numbers_are_written_in_a_buffer() {
    let mut b = [0u8; 20];
    for n in [0, 7, 10, 4096, usize::MAX] {
        assert_eq!(dec(n, &mut b), n.to_string());
    }
}

#[test]
fn a_fade_runs_from_nothing_to_everything_and_then_reports_rest() {
    let t0 = Instant::now();
    let mut f = Fade::rising(0.16);
    assert_eq!(f.value(), 0.0);
    assert!(f.step(t0), "the first frame is the invisible one");
    assert_eq!(f.value(), 0.0);
    assert!(f.step(t0 + std::time::Duration::from_millis(80)));
    assert!(f.value() > 0.3 && f.value() < 0.7, "{}", f.value());
    assert!(!f.step(t0 + std::time::Duration::from_millis(400)));
    assert_eq!(f.value(), 1.0);
    assert!(!Fade::full().animating());
}

#[test]
fn a_modal_card_is_centred_clamped_and_can_hang_from_the_top() {
    let m = Modal::new(500, 300);
    let (x, y, w, h) = m.rect(G);
    assert_eq!((w, h), (500, 300));
    assert_eq!(x, 200);
    assert_eq!(y, TITLE_H as i32 + (620 - TITLE_H as i32 - 300) / 2);
    let p = Modal::new(580, 470).at_top(60);
    assert_eq!(p.rect(G).1, 60);
    let narrow = Geo { w: 400, ..G };
    assert_eq!(p.rect(narrow).2, 400 - 2 * EDGE);
    let short = Geo { h: 300, ..G };
    let (_, y, _, h) = p.rect(short);
    assert!(y >= TITLE_H as i32 && y + h <= 300 - EDGE, "{y} {h}");
    assert!(p.contains(G, 450.0, 100.0) && !p.contains(G, 450.0, 30.0));
}

#[test]
fn the_scrim_dims_everything_under_the_title_bar_and_nothing_above() {
    let mut fb = vec![0u32; 900 * 620];
    let mut p = Paint { fb: &mut fb, w: 900, h: 620, ox: 0, oy: 0, fade: 1.0 };
    scrim(&mut p, G);
    assert_eq!(fb[(TITLE_H - 1) * 900 + 450], 0, "the title bar is left alone");
    assert_ne!(fb[(TITLE_H + 1) * 900 + 450], 0);
    assert_eq!(fb[619 * 900], 0);
    assert_ne!(fb[619 * 900 + 450], 0);
}

#[test]
fn a_card_paints_inside_its_shadow_and_fades_with_the_paint() {
    let ink = |fade: f32| {
        let mut fb = vec![0u32; 400 * 300];
        let mut p = Paint { fb: &mut fb, w: 400, h: 300, ox: 0, oy: 0, fade };
        card(&mut p, (100, 80, 200, 120), 16.0, CARD, 0.10, SHADOW_CARD);
        fb[140 * 400 + 200]
    };
    assert_eq!(ink(1.0) >> 24, 255, "an opaque body");
    assert_eq!(ink(0.0), 0);
    let half = ink(0.5) >> 24;
    assert!(half > 100 && half < 160, "{half}");
}

#[test]
fn a_fill_blends_like_put_stores_when_opaque_and_stays_inside_the_buffer() {
    let start = 0xc010_2030u32;
    let (c, w, h) = ([1.0, 0.0, 0.5], 12usize, 6usize);
    for (a, fade) in [(0.5, 1.0), (0.25, 1.0), (1.0, 0.5), (0.9, 0.9), (1.0, 1.0)] {
        let mut fast = vec![start; w * h];
        let mut slow = vec![start; w * h];
        fill(&mut Paint { fb: &mut fast, w, h, ox: 2, oy: 1, fade }, 1, 1, 5, 3, c, a);
        let mut p = Paint { fb: &mut slow, w, h, ox: 2, oy: 1, fade };
        p.shape((1, 1, 6, 4), c, a, &|_, _| 1.0);
        for (i, (f, s)) in fast.iter().zip(&slow).enumerate() {
            for shift in [0, 8, 16, 24] {
                let d = (f >> shift & 255).abs_diff(s >> shift & 255);
                assert!(d <= 1, "alpha {a} fade {fade}: pixel {i} channel {shift}: {f:#x} vs {s:#x}");
            }
        }
        assert_eq!(fast.iter().filter(|&&px| px != start).count(), 15);
    }
    let mut fb = vec![start; w * h];
    let mut p = Paint { fb: &mut fb, w, h, ox: 0, oy: 0, fade: 1.0 };
    fill(&mut p, -3, -3, 5, 5, [0.0, 1.0, 0.0], 1.0);
    fill(&mut p, 10, 4, 50, 50, [0.0, 1.0, 0.0], 0.5);
    fill(&mut p, 100, 100, 5, 5, [0.0, 1.0, 0.0], 1.0);
    fill(&mut p, 0, 0, 0, 5, [0.0, 1.0, 0.0], 1.0);
    assert_eq!(fb[0], 0xff00_ff00);
    assert_eq!(fb[2 * w + 2], start, "2 px in and 2 down is already outside the 2x2 that was inside");
    assert_ne!(fb[5 * w + 11], start);
}

#[test]
fn presses_close_together_count_up_to_three_and_start_again() {
    let mut c = Clicks::default();
    assert_eq!(c.press(1000), 1);
    assert_eq!(c.press(1200), 2);
    assert_eq!(c.press(1400), 3);
    assert_eq!(c.press(1600), 1, "a fourth is a new first");
    assert_eq!(c.press(3000), 1, "too late");
    assert_eq!(c.press(u32::MAX - 100), 1);
    assert_eq!(c.press(100), 2, "the clock wraps");
}

#[test]
fn buttons_are_as_wide_as_their_label_and_the_primary_one_is_light() {
    let t = Text::load();
    assert_eq!(button_width(&t, "OK"), t.width("OK", PX) + 32);
    let render = |primary: bool, lit: bool| {
        let mut fb = vec![0u32; 200 * 50];
        let mut p = Paint { fb: &mut fb, w: 200, h: 50, ox: 0, oy: 0, fade: 1.0 };
        button(&mut p, &t, (10, 8, 120, BTN_H), "Create", primary, lit);
        fb[20 * 200 + 14]
    };
    assert!(render(true, false) >> 8 & 255 > 200, "light fill");
    assert!(render(false, false) >> 8 & 255 < 60 && render(false, false) >> 24 != 0, "a faint fill");
    assert!(render(false, true) >> 24 > render(false, false) >> 24, "lighter under the pointer");
}

#[test]
fn key_caps_are_one_per_key_and_end_where_they_were_told() {
    let t = Text::load();
    let mut fb = vec![0u32; 300 * 40];
    let mut p = Paint { fb: &mut fb, w: 300, h: 40, ox: 0, oy: 0, fade: 1.0 };
    let left = kbd_row(&mut p, &t, 280, 20, "Ctrl+Space", 1.0);
    let one = kbd_row(&mut p, &t, 280, 20, "Alt", 1.0);
    assert!(left < one && one < 280);
    assert_eq!(280 - one, kbd_width(&t, Cap::Text("Alt")));
    assert!(fb.iter().any(|&px| px >> 24 != 0));
}

struct Probe {
    log: Rc<RefCell<Vec<String>>>,
    on_key: Out,
    card: Rect,
    esc: bool,
}

impl Overlay for Probe {
    fn key(&mut self, k: &Key, _: &Cx) -> Out {
        self.log.borrow_mut().push(format!("key {:#x}", k.sym));
        std::mem::replace(&mut self.on_key, Out::None)
    }
    fn paste(&mut self, text: &str, _: &Cx) -> Out {
        self.log.borrow_mut().push(format!("paste {text}"));
        Out::Redraw
    }
    fn pointer(&mut self, x: f32, y: f32, _: &Cx) -> Out {
        self.log.borrow_mut().push(format!("move {x},{y}"));
        Out::Redraw
    }
    fn button(&mut self, c: Click, _: &Cx) -> Out {
        self.log.borrow_mut().push(format!("button {} {}", c.pressed, c.x));
        if c.pressed { Out::Run(7) } else { Out::None }
    }
    fn scroll(&mut self, dy: f32, _: f32, _: f32, _: &Cx) -> Out {
        self.log.borrow_mut().push(format!("scroll {dy}"));
        Out::Redraw
    }
    fn contains(&self, x: f32, y: f32, _: &Cx) -> bool {
        inside(self.card, x, y)
    }
    fn draw(&self, _: &mut Paint, _: &Cx) {
        self.log.borrow_mut().push("draw".into());
    }
    fn handles_escape(&self) -> bool {
        self.esc
    }
}

struct Clip(Option<String>, Vec<String>);

impl Clipboard for Clip {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }
    fn set(&mut self, text: &str) {
        self.1.push(text.into());
    }
}

fn key(sym: u32) -> Key {
    Key { sym, ..Key::default() }
}

fn open(on_key: Out, esc: bool) -> (Stack, Rc<RefCell<Vec<String>>>) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = Stack::default();
    s.open(1, Box::new(Probe { log: log.clone(), on_key, card: (100, 100, 300, 200), esc }));
    (s, log)
}

#[test]
fn with_nothing_open_nothing_is_taken() {
    let mut s = Stack::default();
    let mut clip = Clip(None, vec![]);
    assert!(!s.is_open() && s.is_empty());
    assert_eq!(s.key(&key(0x61), G, &mut clip), Reply::default());
    assert_eq!(s.pointer(1.0, 1.0, G), Reply::default());
    assert_eq!(s.button(Click { x: 1.0, y: 1.0, pressed: true, time: 0 }, G), Reply::default());
    assert_eq!(s.scroll(10.0, 1.0, 1.0, G), Reply::default());
    assert!(!s.draw(&mut [], (0, 0), (0, 0), G, Instant::now()));
}

struct Typed {
    n: u32,
}

impl Overlay for Typed {
    fn key(&mut self, _: &Key, _: &Cx) -> Out {
        Out::None
    }
    fn draw(&self, _: &mut Paint, _: &Cx) {}
    fn draw_grid(&self, p: &mut Paint, grid: &mut dyn Grid, _: &Cx) {
        let mut rows = String::new();
        let running = grid.tail(self.n, 3, &mut rows);
        grid.text(p, 4, 5, &format!("{rows}{running}"), 0.75, [1.0; 3]);
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }
}

#[derive(Default)]
struct Spy(Vec<String>);

impl Grid for Spy {
    fn tail(&mut self, id: u32, rows: usize, out: &mut String) -> bool {
        self.0.push(format!("tail {id} {rows}"));
        out.push_str("row");
        true
    }
    fn text(&mut self, _: &mut Paint, x: i32, cy: i32, s: &str, scale: f32, _: [f32; 3]) {
        self.0.push(format!("text {x},{cy} {s} {scale}"));
    }
    fn metrics(&self, _: f32) -> (i32, i32) {
        (7, 16)
    }
}

#[test]
fn an_act_runs_the_command_and_keeps_the_overlay_open() {
    let (mut s, _) = open(Out::Act(9), false);
    let mut clip = Clip(None, vec![]);
    let r = s.key(&key(0x61), G, &mut clip);
    assert_eq!(r, Reply { taken: true, redraw: true, ran: Some(Ran { tag: 1, id: 9 }), ..Reply::default() });
    assert!(s.is_open() && s.has(1), "unlike Run, the overlay stays");
    let (mut s, _) = open(Out::Run(9), false);
    let r = s.key(&key(0x61), G, &mut clip);
    assert!(r.closed && !s.is_open(), "Run closes it");
}

#[test]
fn the_app_reaches_an_open_overlay_by_its_tag_and_type_and_the_top_one_is_known() {
    let mut s = Stack::default();
    assert_eq!(s.top(), None);
    s.open(5, Box::new(Typed { n: 1 }));
    let (log, _) = (Rc::new(RefCell::new(Vec::new())), ());
    s.open(6, Box::new(Probe { log, on_key: Out::None, card: (0, 0, 1, 1), esc: false }));
    assert_eq!(s.top(), Some(6));
    s.with::<Typed>(5).expect("the overlay under tag 5 is a Typed").n = 42;
    assert_eq!(s.with::<Typed>(5).map(|t| t.n), Some(42));
    assert!(s.with::<Typed>(6).is_none(), "the probe does not offer itself, and is not a Typed");
    assert!(s.with::<Typed>(7).is_none(), "nothing under tag 7");
    assert!(s.with::<Probe>(5).is_none(), "the wrong type");
    s.close(6);
    assert_eq!(s.top(), Some(5));
}

#[test]
fn the_grid_is_handed_to_each_overlay_after_it_is_drawn() {
    let mut s = Stack::default();
    s.open(5, Box::new(Typed { n: 7 }));
    let mut fb = vec![0u32; 20 * 20];
    let mut spy = Spy::default();
    s.draw_with(&mut fb, (20, 20), (0, 0), G, Instant::now(), &mut spy);
    assert_eq!(spy.0, ["tail 7 3", "text 4,5 rowtrue 0.75"]);
    s.draw(&mut fb, (20, 20), (0, 0), G, Instant::now());
    assert_eq!(spy.0.len(), 2);
    let mut none = NoGrid;
    let mut rows = String::new();
    assert!(!none.tail(1, 3, &mut rows) && rows.is_empty());
    assert!(none.metrics(0.75).0 > 0 && none.metrics(0.75).1 > 0);
}

#[test]
fn an_open_overlay_takes_every_key_and_escape_closes_it() {
    let (mut s, log) = open(Out::None, false);
    let mut clip = Clip(None, vec![]);
    let r = s.key(&key(0x61), G, &mut clip);
    assert!(r.taken && !r.closed && !r.redraw);
    assert_eq!(log.borrow().as_slice(), ["key 0x61"]);
    let r = s.key(&key(sym::ESCAPE), G, &mut clip);
    assert!(r.taken && r.closed && r.ran.is_none());
    assert_eq!(log.borrow().len(), 1, "the overlay never saw the Esc");
    assert!(!s.is_open() && s.is_empty(), "and the font went with it");
    assert_eq!(s.key(&key(0x61), G, &mut clip), Reply::default(), "the next key is the terminal's");
}

#[test]
fn an_overlay_with_its_own_escape_gets_it() {
    let (mut s, log) = open(Out::Redraw, true);
    let r = s.key(&key(sym::ESCAPE), G, &mut Clip(None, vec![]));
    assert!(r.taken && r.redraw && !r.closed);
    assert_eq!(log.borrow().as_slice(), ["key 0xff1b"]);
    assert!(s.is_open());
}

#[test]
fn running_a_command_closes_the_overlay_and_names_who_ran_it() {
    let (mut s, _) = open(Out::Run(42), false);
    let r = s.key(&key(sym::RETURN), G, &mut Clip(None, vec![]));
    assert_eq!(r.ran, Some(Ran { tag: 1, id: 42 }));
    assert!(r.closed && !s.is_open());
}

#[test]
fn a_paste_reads_the_clipboard_only_when_asked_and_hands_the_text_in() {
    let (mut s, log) = open(Out::Paste, false);
    let mut clip = Clip(Some("hello".into()), vec![]);
    let r = s.key(&key(0x76), G, &mut clip);
    assert!(r.taken && r.redraw);
    assert_eq!(log.borrow().as_slice(), ["key 0x76", "paste hello"]);
    let (mut s, log) = open(Out::Paste, false);
    let r = s.key(&key(0x76), G, &mut Clip(None, vec![]));
    assert!(r.taken && !r.redraw);
    assert_eq!(log.borrow().len(), 1);
    let (mut s, _) = open(Out::Copy("sel".into()), false);
    let mut clip = Clip(None, vec![]);
    s.key(&key(0x63), G, &mut clip);
    assert_eq!(clip.1, ["sel"]);
}

#[test]
fn a_press_outside_closes_and_the_release_is_swallowed_a_press_inside_is_the_overlays() {
    let (mut s, log) = open(Out::None, false);
    let r = s.button(Click { x: 10.0, y: 10.0, pressed: true, time: 1 }, G);
    assert!(r.taken && r.closed);
    assert!(!s.is_open());
    assert_eq!(s.button(Click { x: 10.0, y: 10.0, pressed: false, time: 2 }, G), Reply::default());
    assert!(log.borrow().is_empty());
    let (mut s, log) = open(Out::None, false);
    let r = s.button(Click { x: 150.0, y: 150.0, pressed: true, time: 1 }, G);
    assert_eq!(r.ran, Some(Ran { tag: 1, id: 7 }));
    assert_eq!(log.borrow().as_slice(), ["button true 150"]);
    let (mut s, _) = open(Out::None, false);
    let r = s.button(Click { x: 10.0, y: 10.0, pressed: false, time: 1 }, G);
    assert!(r.taken && !r.closed && s.is_open());
}

#[test]
fn pointer_and_wheel_reach_the_top_overlay_and_the_wheel_only_inside_it() {
    let (mut s, log) = open(Out::None, false);
    let r = s.pointer(120.0, 130.0, G);
    assert!(r.taken && r.redraw && r.cursor == Some(Cursor::Default));
    let r = s.scroll(48.0, 150.0, 150.0, G);
    assert!(r.redraw);
    let r = s.scroll(48.0, 5.0, 5.0, G);
    assert!(r.taken && !r.redraw, "the wheel over the scrim does nothing");
    assert_eq!(log.borrow().as_slice(), ["move 120,130", "scroll 48"]);
}

#[test]
fn the_top_of_the_stack_has_the_input_and_the_one_below_waits() {
    let la = Rc::new(RefCell::new(Vec::new()));
    let lb = Rc::new(RefCell::new(Vec::new()));
    let mut s = Stack::default();
    let probe = |log: &Rc<RefCell<Vec<String>>>| Box::new(Probe { log: log.clone(), on_key: Out::None, card: (0, 0, 900, 620), esc: false });
    s.open(1, probe(&la));
    s.open(2, probe(&lb));
    let mut clip = Clip(None, vec![]);
    s.key(&key(0x61), G, &mut clip);
    assert!(la.borrow().is_empty() && lb.borrow().len() == 1);
    s.key(&key(sym::ESCAPE), G, &mut clip);
    assert!(s.is_open() && s.has(1) && !s.has(2));
    s.key(&key(0x62), G, &mut clip);
    assert_eq!(la.borrow().as_slice(), ["key 0x62"]);
    s.open(1, probe(&lb));
    s.key(&key(0x63), G, &mut clip);
    assert_eq!(la.borrow().len(), 1);
}

#[test]
fn drawing_goes_bottom_to_top_and_asks_for_frames_only_while_something_animates() {
    let (mut s, log) = open(Out::None, false);
    let mut fb = vec![0u32; 10 * 10];
    assert!(!s.draw(&mut fb, (10, 10), (0, 0), G, Instant::now()), "the probe does not animate");
    assert_eq!(log.borrow().as_slice(), ["draw"]);
    let now = Instant::now();
    s.toast("hello", None, 1, now);
    assert!(s.draw(&mut fb, (10, 10), (0, 0), G, now), "a toast fading in wants frames");
    assert!(!s.is_empty());
}

#[test]
fn the_toast_is_not_an_overlay_it_takes_neither_keys_nor_the_pointer_away_from_the_grid() {
    let mut s = Stack::default();
    let now = Instant::now();
    s.toast("Window closed", Some("Undo"), 9, now);
    assert!(!s.is_open() && !s.is_empty());
    let mut clip = Clip(None, vec![]);
    assert_eq!(s.key(&key(0x61), G, &mut clip), Reply::default(), "a toast never has the keyboard");
    assert!(!s.pointer(5.0, 5.0, G).taken);
    let at = |ms: u64| now + std::time::Duration::from_millis(ms);
    assert_eq!(s.deadline(now), Some(at(6250)), "the wake that starts the fade out");
    assert_eq!(s.tick(at(3000)), Tick::Rest, "in its stay nothing has to be drawn");
    assert_eq!(s.tick(at(6300)), Tick::Repaint, "fading out");
    assert_eq!(s.deadline(at(6300)), Some(at(6500)));
    assert_eq!(s.tick(at(60_000)), Tick::Gone);
    assert!(s.is_empty() && s.deadline(now).is_none(), "nothing is left to wake the loop");
    assert_eq!(s.tick(at(60_001)), Tick::Rest);
}
