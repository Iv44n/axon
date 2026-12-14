use super::*;

#[test]
fn incremental_repaint_matches_a_full_one() {
    let steps: [(Ui, &str, &str); 7] = [
        (Ui::IDLE, "one", SHELL),
        (Ui { hover: 1, ..Ui::IDLE }, "one", ""),
        (Ui { hover: 3, down: true, ..Ui::IDLE }, "a longer title here", "\r\nmore output\r\n$ "),
        (Ui { focused: false, ..Ui::IDLE }, "a longer title here", ""),
        (Ui { maximized: true, ..Ui::IDLE }, "x", "ls\r\n"),
        (Ui::IDLE, "back", "\x1b[2J\x1b[H$ "),
        (Ui { hover: 2, ..Ui::IDLE }, "back", "\x1b[31mred\x1b[0m"),
    ];
    let new = |s: &Soft| {
        let (cw, ch) = s.cell();
        let (cols, rows) = session::grid_size(W, H, cw, ch, s.pad, s.top, s.bottom);
        Term::new(Config::default(), &session::Size { cols, rows }, VoidListener)
    };
    let mut soft = Soft::new(&FontCfg::sized(PX), OPACITY);
    let mut term = new(&soft);
    let mut view = View::new();
    let mut fb = Vec::new();
    let mut input = String::new();
    for (n, (ui, title, out)) in steps.into_iter().enumerate() {
        input.push_str(out);
        let (ml, mt, mb) = geom::margins(ui.maximized);
        let (w, h) = (W as usize + 2 * ml, H as usize + mt + mb);
        if fb.len() != w * h {
            fb = vec![0xdead_beef; w * h];
        }
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut term, out.as_bytes());
        soft.set_title(title, "");
        soft.set_ui(ui);
        view.build(&mut term, ui.focused, &mut Target { soft: &mut soft, fb: &mut fb, w, h });

        let mut fresh = Soft::new(&FontCfg::sized(PX), OPACITY);
        let mut fresh_term = new(&fresh);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut fresh_term, input.as_bytes());
        fresh.set_title(title, "");
        fresh.set_ui(ui);
        let mut full = vec![0u32; w * h];
        View::new().build(&mut fresh_term, ui.focused, &mut Target { soft: &mut fresh, fb: &mut full, w, h });
        let diff = fb.iter().zip(&full).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "step {n}: {diff} pixels differ from a full repaint");
    }
}

#[test]
fn turning_the_spinners_matches_painting_the_list_again() {
    let names: Vec<&str> = scenes().iter().filter(|s| s.list.status.contains(&Status::Running) || s.panes.is_some_and(|p| p.n > 1)).map(|s| s.name).collect();
    assert!(names.len() >= 5, "{names:?}");
    for name in names {
        for (from, to) in [(0.0, 0.3), (0.125, 0.7), (0.9, 0.05)] {
            let scene = |phase, respin| {
                let mut s = scenes().into_iter().find(|s| s.name == name).unwrap();
                (s.list.phase, s.list.respin) = (phase, respin);
                render(&s)
            };
            let (again, whole) = (scene(from, Some(to)), scene(to, None));
            assert_eq!((again.1, again.2), (whole.1, whole.2));
            let diff = again.0.iter().zip(&whole.0).filter(|(a, b)| a != b).count();
            assert_eq!(diff, 0, "{name}: {diff} pixels differ after turning the spinners from {from} to {to}");
        }
    }
}

#[test]
fn the_docked_panel_survives_the_grid_repainting_beside_it() {
    use crate::settings::Page;
    let steps: [(&str, Page, bool); 6] = [
        (SHELL, Page::Font, true),
        ("\r\nmore output\r\n$ ", Page::Font, false),
        ("x", Page::Font, false),
        ("\x1b[2J\x1b[H$ ", Page::Input, true),
        ("\r\nls\r\n", Page::Input, false),
        ("\x1b[31mred\x1b[0m", Page::Windows, true),
    ];
    let pw = crate::render::soft::Dock::panel_width(W);
    let make = || {
        let mut soft = Soft::new(&FontCfg::sized(PX), OPACITY);
        let (cw, ch) = soft.cell();
        soft.set_docks(Dock::default(), Dock { w: pw, left: false });
        let (cols, rows) = session::grid_size(W - pw, H, cw, ch, soft.pad, soft.top, soft.bottom);
        let term = Term::new(Config::default(), &session::Size { cols, rows }, VoidListener);
        (soft, term)
    };
    let (ml, mt, mb) = geom::margins(false);
    let (w, h) = (W as usize + 2 * ml, H as usize + mt + mb);
    let panel = |soft: &Soft, page| {
        let mut p = Settings::new(&FontCfg::sized(PX), OPACITY, Vec::new());
        p.place(soft.prefs_box((W, H)).unwrap(), false);
        p.page = page;
        p
    };
    let (mut soft, mut term) = make();
    let (mut view, mut fb, mut seen) = (View::new(), vec![0xdead_beefu32; w * h], String::new());
    for (n, (out, page, changed)) in steps.into_iter().enumerate() {
        seen.push_str(out);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut term, out.as_bytes());
        soft.set_ui(Ui { prefs: true, ..Ui::IDLE });
        view.build(&mut term, true, &mut Target { soft: &mut soft, fb: &mut fb, w, h });
        if soft.last_full || changed {
            soft.clear_rect(&mut fb, soft.prefs_rect().unwrap());
            panel(&soft, page).draw(&mut fb, w, h, (ml, mt));
        }

        let (mut fresh, mut fterm) = make();
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut fterm, seen.as_bytes());
        fresh.set_ui(Ui { prefs: true, ..Ui::IDLE });
        let mut full = vec![0u32; w * h];
        View::new().build(&mut fterm, true, &mut Target { soft: &mut fresh, fb: &mut full, w, h });
        fresh.clear_rect(&mut full, fresh.prefs_rect().unwrap());
        panel(&fresh, page).draw(&mut full, w, h, (ml, mt));
        let diff = fb.iter().zip(&full).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "step {n}: {diff} pixels differ from a full repaint");
    }
}

#[test]
fn a_toast_fading_over_the_window_repaints_only_its_box_like_a_full_frame() {
    use std::time::{Duration, Instant};

    use crate::ui::overlay::{Extent, Geo, Stack};

    let g = Geo { w: W as i32, h: H as i32, square: false };
    let (ml, mt, mb) = geom::margins(false);
    let (w, h) = (W as usize + 2 * ml, H as usize + mt + mb);
    let make = || {
        let mut soft = Soft::new(&FontCfg::sized(PX), OPACITY);
        let (cw, ch) = soft.cell();
        let (cols, rows) = session::grid_size(W, H, cw, ch, soft.pad, soft.top, soft.bottom);
        soft.set_status("zsh", "main", cols, rows);
        (soft, Term::new(Config::default(), &session::Size { cols, rows }, VoidListener))
    };
    let t0 = Instant::now();
    let mut stack = Stack::default();
    stack.toast("Closed \u{ab}arcton\u{bb}", Some("Undo"), 1, t0);
    let steps: [(u64, &str); 8] = [(0, SHELL), (60, ""), (130, "\r\n$ ls\r\n"), (400, ""), (3000, "x"), (6300, ""), (6420, "\r\nmore output\r\n"), (6600, "")];
    let (mut soft, mut term) = make();
    let (mut view, mut fb, mut seen, mut extent) = (View::new(), vec![0xdead_beefu32; w * h], String::new(), Extent::Nothing);
    let mut partial = 0;
    for (n, (ms, out)) in steps.into_iter().enumerate() {
        let now = t0 + Duration::from_millis(ms);
        seen.push_str(out);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut term, out.as_bytes());
        stack.tick(now);
        let now_extent = stack.extent(g);
        match std::mem::replace(&mut extent, now_extent).to_restore(now_extent) {
            None => {}
            Some(Extent::Part((x, y, bw, bh))) => {
                let r = panes::Rect::new(x, y, bw, bh);
                assert!(soft.restore(r), "step {n}: the toast's box is a part of the frame");
                for row in soft.rows_under(0, r.y, r.y2()) {
                    view.invalidate_row(row);
                }
            }
            Some(_) => soft.invalidate(),
        }
        view.build(&mut term, true, &mut Target { soft: &mut soft, fb: &mut fb, w, h });
        partial += !soft.last_full as usize;
        stack.draw(&mut fb, (w, h), (ml, mt), g, now);

        let (mut fresh, mut fterm) = make();
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut fterm, seen.as_bytes());
        let mut full = vec![0u32; w * h];
        View::new().build(&mut fterm, true, &mut Target { soft: &mut fresh, fb: &mut full, w, h });
        stack.draw(&mut full, (w, h), (ml, mt), g, now);
        let diff = fb.iter().zip(&full).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "step {n} ({ms} ms): {diff} pixels differ from a full repaint");
    }
    assert!(partial >= 6, "the fade was painted part by part, not a window each time ({partial} of {} frames)", steps.len());
}

#[test]
fn chips_repaint_incrementally_like_a_full_frame() {
    let prompt = |n: u32| format!("\x1b[8;38;2;0;0;{n}m \x1b[0m\r\nme$ \x1b[8m \x1b[0m");
    let mut other = sample_context();
    other.text[Chip::Dir as usize] = "~/elsewhere".into();
    let chips = [Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes];
    type Step = (String, bool, Option<(u32, i32)>, bool);
    let steps: Vec<Step> = vec![
        (format!("first\r\n{}", prompt(1)), true, Some((1, 0)), false),
        ("ls -la".into(), true, None, false),
        (format!("\r\nout-a\r\nout-b\r\n{}", prompt(2)), true, Some((2, 0)), false),
        (String::new(), true, None, true),
        ("\r\n".repeat(30) + &prompt(3), true, Some((3, 127)), false),
        (String::new(), false, None, false),
        ("x".into(), true, None, false),
        (format!("\r\n\x1b[2J\x1b[H{}", prompt(4)), true, Some((4, 0)), false),
    ];
    let make = || {
        let soft = Soft::new(&FontCfg::sized(PX), OPACITY);
        let (cw, ch) = soft.cell();
        let (cols, rows) = session::grid_size(W, H, cw, ch, soft.pad, soft.top, soft.bottom);
        (soft, Term::new(Config::default(), &session::Size { cols, rows }, VoidListener))
    };
    let (mut soft, mut term) = make();
    let (mut view, mut chips_state, mut history) = (View::new(), bar::Chips::default(), History::default());
    let (w, h) = (W as usize + 2 * geom::margins(false).0, H as usize + geom::margins(false).1 + geom::margins(false).2);
    let mut fb = vec![0xdead_beefu32; w * h];
    let mut seen = String::new();
    let t0 = std::time::Instant::now();
    for (i, (out, on, came, change)) in steps.iter().enumerate() {
        seen.push_str(out);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut term, out.as_bytes());
        if let Some((n, status)) = *came {
            if n > 1 {
                history.start(t0);
            }
            history.prompt(n, status, t0 + std::time::Duration::from_millis(100 * n as u64), &sample_context());
        }
        if *change {
            history.set_ctx(&other);
        }
        chips_state.frame(bar::Frame { on: *on, changed: false, focused: true, hover: None }, &history, &mut term, &mut view, &mut Target { soft: &mut soft, fb: &mut fb, w, h });
        chips_state.paint(&history, &chips, &view, &mut soft, &mut fb, (w, h));

        let (mut fsoft, mut fterm) = make();
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut fterm, seen.as_bytes());
        let mut full = vec![0u32; w * h];
        let (mut fchips, mut fview) = (bar::Chips::default(), View::new());
        fchips.frame(bar::Frame { on: *on, changed: true, focused: true, hover: None }, &history, &mut fterm, &mut fview, &mut Target { soft: &mut fsoft, fb: &mut full, w, h });
        fchips.paint(&history, &chips, &fview, &mut fsoft, &mut full, (w, h));
        let diff = fb.iter().zip(&full).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "step {i}: {diff} pixels differ from a full repaint");
    }
}

#[test]
fn panes_repaint_incrementally_like_a_full_frame() {
    struct Pane {
        term: Term<VoidListener>,
        view: View,
        chips: bar::Chips,
    }
    let make_soft = || {
        let mut soft = Soft::new(&FontCfg::sized(PX), OPACITY);
        soft.set_docks(Dock { w: 220, left: true }, Dock::default());
        soft
    };
    let (ml, mt, mb) = geom::margins(false);
    let (w, h) = (W as usize + 2 * ml, H as usize + mt + mb);
    let frame = |soft: &mut Soft, panes: &mut Vec<Pane>, fb: &mut Vec<u32>, kind: panes::Kind, focus: usize, cross: Option<usize>, last_cross: Option<usize>| {
        let n = panes.len();
        let ws = soft.workspace(W, H);
        let slots: Vec<Slot> = (0..n).map(|i| Slot { rect: panes::rect(kind, n, i, ws, &panes::Tracks::EVEN), focus: i == focus, framed: n > 1 }).collect();
        soft.set_layout(&slots);
        soft.set_status("zsh", "main", 10, 5);
        for i in [last_cross, cross].into_iter().flatten().filter(|&i| i < n) {
            for r in soft.close_rows(i) {
                panes[i].view.invalidate_row(r);
            }
        }
        for (i, p) in panes.iter_mut().enumerate() {
            soft.select(i);
            soft.set_dim(if i == focus { 255 } else { UNFOCUSED });
            p.chips.frame(bar::Frame { on: false, changed: false, focused: i == focus, hover: None }, &History::default(), &mut p.term, &mut p.view, &mut Target { soft, fb, w, h });
            p.chips.paint(&History::default(), &[], &p.view, soft, fb, (w, h));
        }
        soft.set_dim(255);
        soft.select(0);
        if let Some(i) = last_cross.filter(|&i| i < n && Some(i) != cross) {
            soft.clear_pane_close(fb, i);
        }
        if let Some(i) = cross {
            soft.paint_pane_close(fb, i, false);
        }
    };
    let new_term = |soft: &Soft, kind: panes::Kind, n: usize, i: usize, text: &str| {
        let ws = soft.workspace(W, H);
        let g = soft.grid(panes::rect(kind, n, i, ws, &panes::Tracks::EVEN), n > 1);
        let mut t = Term::new(Config::default(), &session::Size { cols: g.cols, rows: g.rows }, VoidListener);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut t, text.as_bytes());
        t
    };
    let kind = panes::Kind::Grid;
    let scroll = "\r\n".repeat(30) + "scrolled\r\n";
    let plan: [(usize, Option<usize>, &str); 7] = [
        (0, None, ""),
        (0, None, "\r\nmore output\r\n$ "),
        (2, None, ""),
        (2, Some(0), "\x1b[31mred\x1b[0m"),
        (2, Some(1), "x"),
        (1, None, scroll.as_str()),
        (1, Some(2), ""),
    ];
    let base = ["$ one", "$ two", "$ three"];
    let mut soft = make_soft();
    let mut panes: Vec<Pane> = (0..3).map(|i| Pane { term: new_term(&soft, kind, 3, i, base[i]), view: View::new(), chips: bar::Chips::default() }).collect();
    let mut texts: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    let mut fb = vec![0xdead_beefu32; w * h];
    let mut last_cross = None;
    for (n, (focus, cross, out)) in plan.into_iter().enumerate() {
        let to = (focus + 2) % 3;
        texts[to].push_str(out);
        Processor::<crate::term::StdSyncHandler>::new().advance(&mut panes[to].term, out.as_bytes());
        frame(&mut soft, &mut panes, &mut fb, kind, focus, cross, last_cross);
        last_cross = cross;

        let mut fresh_soft = make_soft();
        let mut fresh: Vec<Pane> = (0..3).map(|i| Pane { term: new_term(&fresh_soft, kind, 3, i, &texts[i]), view: View::new(), chips: bar::Chips::default() }).collect();
        let mut full = vec![0u32; w * h];
        frame(&mut fresh_soft, &mut fresh, &mut full, kind, focus, cross, None);
        let diff = fb.iter().zip(&full).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "step {n}: {diff} pixels differ from a full repaint");
    }
}

#[test]
fn background_coloured_cells_are_glass() {
    let paint = |input: &str| {
        let s = Scene { input: Box::leak(input.to_owned().into_boxed_str()), ..scenes().remove(0) };
        render(&s).0
    };
    let bg = palette::BG;
    let explicit = format!("\x1b[48;2;{};{};{}m          \x1b[0m\r\n\x1b[41m          \x1b[0m", bg.r, bg.g, bg.b);
    let (glass, painted) = (paint("          \r\n          "), paint(&explicit));
    let diff = glass.iter().zip(&painted).filter(|(a, b)| a != b).count();
    let (cw, ch) = Soft::new(&FontCfg::sized(PX), OPACITY).cell();
    assert_eq!(diff, (10 * cw * ch) as usize);
}

#[test]
fn the_status_bar_takes_rows_and_draws_its_text_in_the_bottom_strip() {
    let (on, off) = (
        {
            let mut s = Soft::new(&FontCfg::sized(PX), OPACITY);
            s.set_ui(Ui { status: true, ..Ui::IDLE });
            s
        },
        Soft::new(&FontCfg::sized(PX), OPACITY),
    );
    let (cw, ch) = on.cell();
    let rows = |s: &Soft| session::grid_size(W, H, cw, ch, s.pad, s.top, s.bottom).1;
    assert!(rows(&on) < rows(&off), "{} rows with the bar, {} without", rows(&on), rows(&off));
    assert_eq!(on.bottom as usize - off.bottom as usize, chrome::STATUS_H + 16 - 14, "the bar and a margin instead of the composer's padding");

    let frame = |name: &str| {
        let s = scenes().into_iter().find(|s| s.name == name).unwrap();
        let (fb, w, _) = render(&s);
        (fb, w)
    };
    let (with, w) = frame("status-bar");
    let (without, _) = frame("rest");
    let (_, _, mb) = geom::margins(false);
    let h = with.len() / w;
    let strip = (h - mb - chrome::STATUS_H)..(h - mb);
    let diff = |rows: std::ops::Range<usize>| rows.flat_map(|y| (0..w).map(move |x| y * w + x)).filter(|&i| with[i] != without[i]).count();
    assert!(diff(strip.clone()) > 800, "the strip has text and keycaps: {} pixels differ", diff(strip.clone()));
    assert_eq!(diff(20..chrome::TITLE_H - 4), 0, "the title bar does not depend on the status bar");
}
