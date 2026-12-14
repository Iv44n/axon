use super::*;
use crate::render::soft::Pen;

pub(super) fn plus(p: &mut Paint, b: Rect, hot: bool) {
    if hot {
        p.rrect(b, 8.0, WHITE, 0.07);
    }
    let c = palette::unit(if hot { palette::FG } else { palette::DIM });
    let (cx, cy) = (b.0 as f32 + b.2 as f32 / 2.0, b.1 as f32 + b.3 as f32 / 2.0);
    p.shape((b.0, b.1, b.0 + b.2, b.1 + b.3), c, 1.0, &|px, py| {
        let d = seg(px, py, (cx - 4.5, cy), (cx + 4.5, cy)).min(seg(px, py, (cx, cy - 4.5), (cx, cy + 4.5)));
        (1.2 - d).clamp(0.0, 1.0)
    });
}

pub(super) fn group_button(p: &mut Paint, b: Rect, hot: bool) {
    if hot {
        p.rrect(b, 8.0, WHITE, 0.07);
    }
    let c = palette::unit(if hot { palette::FG } else { palette::DIM });
    icons::paint(p, Icon::Group, (b.0 as f32 + b.2 as f32 / 2.0, b.1 as f32 + b.3 as f32 / 2.0), 14.0, 1.5, c, 1.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Grouping {
    No,
    Bar(u8),
    Tint(u8),
}

#[derive(Clone, Copy)]
pub(super) struct Ink {
    pub(super) over: bool,
    pub(super) cross_hot: bool,
    pub(super) group: Grouping,
    pub(super) bcw: i32,
    pub(super) phase: f32,
    pub(super) fade: f32,
}

pub(super) fn spinner(p: &mut Paint, cx: f32, cy: f32, d: f32, c: [f32; 3], track: f32, phase: f32) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
    let thick = 1.6;
    let r = d / 2.0 - thick / 2.0;
    let mid = -FRAC_PI_2 + phase * TAU;
    let o = d / 2.0 + 1.0;
    p.shape(((cx - o) as i32, (cy - o) as i32, (cx + o) as i32 + 1, (cy + o) as i32 + 1), c, 1.0, &|px, py| {
        let (dx, dy) = (px - cx, py - cy);
        let ring = (thick / 2.0 + 0.5 - (dx.hypot(dy) - r).abs()).clamp(0.0, 1.0);
        if ring <= 0.0 {
            return 0.0;
        }
        let a = (dy.atan2(dx) - mid + PI).rem_euclid(TAU) - PI;
        let arc = ((FRAC_PI_4 - a.abs()) * r + 0.5).clamp(0.0, 1.0);
        ring * (track + (1.0 - track) * arc)
    });
}

pub(super) fn status_icon(p: &mut Paint, cx: f32, cy: f32, st: Status, idle: [f32; 3], phase: f32) {
    match st {
        Status::Idle => {
            let (x, y) = (cx as i32, cy as i32);
            p.shape((x - 8, y - 8, x + 9, y + 9), idle, 1.0, &|px, py| {
                let d = seg(px, py, (cx - 4.5, cy - 3.5), (cx - 1.0, cy)).min(seg(px, py, (cx - 1.0, cy), (cx - 4.5, cy + 3.5))).min(seg(px, py, (cx + 1.0, cy + 3.5), (cx + 5.0, cy + 3.5)));
                (1.1 - d).clamp(0.0, 1.0)
            });
        }
        Status::Running => spinner(p, cx, cy, 11.0, palette::unit(palette::ACCENT), 0.28, phase),
        Status::Agent(a, s) => icons::agent(p, a, s, cx, cy, 14.0, 1.0),
        Status::Remote => p.disc(cx, cy, 4.0, palette::unit(palette::CYAN), 1.0),
        Status::Failed => p.disc(cx, cy, 3.5, palette::unit(palette::RED), 1.0),
    }
}

pub(super) fn badge_w(panes: usize, cw: i32) -> i32 {
    if panes < 2 { 0 } else { digits(panes) * cw + 10 }
}

pub(super) fn badge_box(b: Rect, w: i32) -> Rect {
    (close_box(b).0 - 7 - w, b.1 + (b.3 - 16) / 2, w, 16)
}

pub(super) fn row_bg(it: &Item, over: bool, group: Grouping) -> ([f32; 3], f32) {
    match (it.selected, group) {
        (true, Grouping::Tint(g)) => (group_color(g), 0.16),
        (true, _) => (WHITE, 0.075),
        (false, _) if over => (WHITE, 0.045),
        _ => (WHITE, 0.0),
    }
}

pub(super) fn row_shapes(p: &mut Paint, b: Rect, it: &Item, k: Ink) {
    let (x, y, rw, rh) = b;
    let Ink { over, cross_hot, group, bcw, phase, fade } = k;
    p.fade = fade;
    let (bg_c, bg) = row_bg(it, over, group);
    if bg > 0.0 {
        if let Grouping::Bar(_) = group {
            let (fx, fy, fw, fh) = ((x - 8) as f32, y as f32, (rw + 8) as f32, rh as f32);
            p.shape((x, y, x + rw, y + rh), bg_c, bg, &|px, py| (0.5 - crate::render::chrome::rounded_rect(px - fx, py - fy, fw, fh, 8.0)).clamp(0.0, 1.0));
        } else {
            p.rrect((x, y, rw, rh), 8.0, bg_c, bg);
        }
    }
    if let Grouping::Bar(g) = group {
        for yy in y..y + rh {
            for xx in x..x + 2 {
                p.put(xx, yy, group_color(g), 0.5);
            }
        }
    }
    let ic = palette::unit(if it.selected || over { palette::DIM } else { palette::FAINT });
    status_icon(p, (x + 9) as f32 + 6.5, y as f32 + rh as f32 / 2.0, it.status, ic, phase);
    let bw = badge_w(it.badge, bcw);
    if bw > 0 {
        let bb = badge_box(b, bw);
        p.rrect(bb, 5.0, WHITE, 0.07);
    }
    if it.unread && !it.selected {
        let tail = (if bw > 0 { badge_box(b, bw).0 } else { close_box(b).0 } - 7) as f32 - 3.0;
        p.disc(tail, y as f32 + rh as f32 / 2.0, 3.0, palette::unit(palette::CYAN), 1.0);
    }
    if over {
        cross(p, close_box(b), cross_hot);
    }
    p.fade = 1.0;
}

pub(super) fn cross(p: &mut Paint, c: Rect, hot: bool) {
    if hot {
        p.rrect(c, 5.0, WHITE, 0.12);
    }
    let (cx, cy) = (c.0 as f32 + c.2 as f32 / 2.0, c.1 as f32 + c.3 as f32 / 2.0);
    let col = palette::unit(if hot { palette::FG } else { palette::DIM });
    p.shape((c.0, c.1, c.0 + c.2, c.1 + c.3), col, 1.0, &|px, py| {
        let d = seg(px, py, (cx - 3.0, cy - 3.0), (cx + 3.0, cy + 3.0)).min(seg(px, py, (cx + 3.0, cy - 3.0), (cx - 3.0, cy + 3.0)));
        (1.0 - d).clamp(0.0, 1.0)
    });
}

pub(super) fn pane_shapes(p: &mut Paint, b: Rect, it: &PaneItem, over: bool, cross_hot: bool, group: Option<u8>, phase: f32) {
    let (x, y, rw, rh) = b;
    let bg = if it.active { 0.07 } else if over { 0.045 } else { 0.0 };
    if bg > 0.0 {
        p.rrect((x, y, rw, rh), 7.0, WHITE, bg);
    }
    if let Some(g) = group {
        for yy in y..y + rh {
            for xx in x - 16..x - 14 {
                p.put(xx, yy, group_color(g), 0.5);
            }
        }
    }
    status_icon(p, (x + 8) as f32 + 6.5, y as f32 + rh as f32 / 2.0, it.status, palette::unit(palette::FAINT), phase);
    if over {
        let c = pane_close_box(b);
        if cross_hot {
            p.rrect(c, 5.0, WHITE, 0.12);
        }
        let (cx, cy) = (c.0 as f32 + c.2 as f32 / 2.0, c.1 as f32 + c.3 as f32 / 2.0);
        let col = palette::unit(if cross_hot { palette::FG } else { palette::DIM });
        p.shape((c.0, c.1, c.0 + c.2, c.1 + c.3), col, 1.0, &|px, py| {
            let d = seg(px, py, (cx - 3.0, cy - 3.0), (cx + 3.0, cy + 3.0)).min(seg(px, py, (cx + 3.0, cy - 3.0), (cx - 3.0, cy + 3.0)));
            (1.0 - d).clamp(0.0, 1.0)
        });
    }
}

pub(super) fn group_dot(p: &mut Paint, cx: f32, cy: f32, g: &GroupItem, phase: f32) {
    let c = group_color(g.color);
    if g.busy {
        spinner(p, cx, cy, 10.0, c, 0.30, phase);
    } else {
        p.disc(cx, cy, 3.5, c, 1.0);
    }
}

pub(super) fn head_shapes(p: &mut Paint, b: Rect, g: &GroupItem, over: bool, phase: f32, fade: f32) {
    let (x, y, w, h) = b;
    let c = group_color(g.color);
    p.fade = fade;
    if over {
        p.rrect((x, y, w, h), 7.0, c, 0.14);
    }
    group_dot(p, (x + 6) as f32 + 3.5, y as f32 + h as f32 / 2.0, g, phase);
    let (cx, cy) = ((x + w - 8) as f32 - 4.0, y as f32 + h as f32 / 2.0);
    let col = palette::unit(palette::FAINT);
    p.shape((x + w - 18, y + 3, x + w - 2, y + h - 3), col, 1.0, &|px, py| {
        let d = if g.collapsed {
            seg(px, py, (cx - 1.5, cy - 3.5), (cx + 2.0, cy)).min(seg(px, py, (cx + 2.0, cy), (cx - 1.5, cy + 3.5)))
        } else {
            seg(px, py, (cx - 3.5, cy - 1.5), (cx, cy + 2.0)).min(seg(px, py, (cx, cy + 2.0), (cx + 3.5, cy - 1.5)))
        };
        (1.0 - d).clamp(0.0, 1.0)
    });
    p.fade = 1.0;
}

pub(super) fn chip_shapes(p: &mut Paint, b: Rect, g: &GroupItem, over: bool, phase: f32, fade: f32) {
    let (x, y, w, h) = b;
    p.fade = fade;
    if over {
        p.rrect((x, y, w, h), 8.0, group_color(g.color), 0.14);
    }
    group_dot(p, (x + CHIP_PAD) as f32 + CHIP_DOT as f32 / 2.0, y as f32 + h as f32 / 2.0, g, phase);
    p.fade = 1.0;
}

pub(super) fn row_text(soft: &Soft, fb: &mut [u32], b: Rect, it: &Item, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, rw, rh) = b;
    let bw = badge_w(it.badge, badge_cw(soft));
    let dot = if it.unread && !it.selected { 6 + 7 } else { 0 };
    let room = (rw - 9 - 13 - 7 - 5 - if over { CLOSE + 6 } else { 18 } - if bw > 0 { bw + 7 } else { 0 } - dot).max(0);
    let c = if it.selected || over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, (x + 9 + 13 + 7, y + rh / 2), it.title, room, Pen { px: TITLE_PX, c, a: fade, weight: 400 }, scratch);
    if bw > 0 {
        let bb = badge_box(b, bw);
        let mut buf = [0u8; 20];
        let n = dec(it.badge, &mut buf);
        let nx = bb.0 + (bb.2 - soft.ui_width(n, BADGE_PX)) / 2;
        soft.ui_text(fb, (nx, bb.1 + bb.3 / 2), n, Pen { px: BADGE_PX, c: palette::DIM, a: fade, weight: 400 }, scratch);
    }
}

pub(super) fn pane_text(soft: &Soft, fb: &mut [u32], b: Rect, it: &PaneItem, over: bool, scratch: &mut Vec<u8>) {
    let (x, y, rw, rh) = b;
    let room = (rw - 8 - 13 - 7 - PANE_RIGHT - CLOSE - 7).max(0);
    let c = if it.active || over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, (x + 8 + 13 + 7, y + rh / 2), it.title, room, Pen { px: PANE_PX, c, a: 1.0, weight: 400 }, scratch);
}

pub(super) fn head_text(soft: &Soft, fb: &mut [u32], b: Rect, g: &GroupItem, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, w, h) = b;
    let mut buf = [0u8; 20];
    let count = dec(g.count, &mut buf);
    let count_w = soft.ui_width(count, COUNT_PX);
    let room = (w - 6 - 7 - 6 - 8 - count_w - 22).max(0);
    let cy = y + h / 2;
    let fg = if over { palette::FG } else { palette::DIM };
    soft.ui_cut_text(fb, (x + 6 + 7 + 6, cy), &g.name, room, Pen { px: GROUP_PX, c: fg, a: fade, weight: crate::render::font::MEDIUM }, scratch);
    soft.ui_text(fb, (x + w - 22 - count_w, cy), count, Pen { px: COUNT_PX, c: palette::FAINT, a: fade, weight: 400 }, scratch);
}

pub(super) fn chip_text(soft: &Soft, fb: &mut [u32], b: Rect, g: &GroupItem, over: bool, fade: f32, scratch: &mut Vec<u8>) {
    let (x, y, _, h) = b;
    let mut buf = [0u8; 20];
    let count = dec(g.count, &mut buf);
    let count_w = soft.ui_width(count, COUNT_PX);
    let cy = y + h / 2;
    let nx = x + CHIP_PAD + CHIP_DOT + CHIP_GAP;
    let fg = if over { palette::FG } else { palette::DIM };
    let name_w = soft.ui_cut_text(fb, (nx, cy), &g.name, g.label_w - count_w, Pen { px: TITLE_PX, c: fg, a: fade, weight: crate::render::font::MEDIUM }, scratch);
    soft.ui_text(fb, (nx + name_w + CHIP_GAP, cy), count, Pen { px: COUNT_PX, c: palette::FAINT, a: fade, weight: 400 }, scratch);
}

pub(super) fn badge_cw(soft: &Soft) -> i32 {
    soft.ui_width("0", BADGE_PX).max(1)
}

pub(super) fn over_row(hover: Option<Part>, i: usize) -> bool {
    matches!(hover, Some(Part::Row(j) | Part::Close(j)) if j == i)
}

pub(super) fn over_pane(hover: Option<Part>, win: usize, idx: usize) -> bool {
    matches!(hover, Some(Part::Pane(w, i) | Part::ClosePane(w, i)) if (w, i) == (win, idx))
}

#[derive(Clone, Copy, Debug)]
pub struct Dragging {
    pub grab: Grab,
    pub target: Option<Target>,
    pub at: (i32, i32),
}

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub entries: &'a [Entry],
    pub groups: &'a [GroupItem],
    pub items: &'a Items,
    pub look: Look,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub hover: Option<Part>,
    pub drag: Option<Dragging>,
    pub phase: f32,
}

pub(super) fn is_grab(e: Entry, drag: Option<Dragging>) -> bool {
    match (drag.map(|d| d.grab), e) {
        (Some(Grab::Win(w)), Entry::Row { win, .. }) => w == win,
        (Some(Grab::Group(g)), Entry::Head(h)) => g == h,
        _ => false,
    }
}

pub(super) fn paint_mark(p: &mut Paint, m: Mark, groups: &[GroupItem], r: f32) {
    match m {
        Mark::Line((x, y, w, h)) => p.shape((x, y, x + w, y + h), palette::unit(palette::ACCENT), 1.0, &|_, _| 1.0),
        Mark::Ring((x, y, w, h), g) => {
            let c = groups.get(g).map_or(palette::unit(palette::ACCENT), |g| group_color(g.color));
            let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
            let t = MARK as f32;
            p.shape((x - MARK - 1, y - MARK - 1, x + w + MARK + 1, y + h + MARK + 1), c, 1.0, &|px, py| {
                let d = crate::render::chrome::rounded_rect(px - fx, py - fy, fw, fh, r);
                (d + 0.5).clamp(0.0, 1.0) * (t + 0.5 - d).clamp(0.0, 1.0)
            });
        }
    }
}

pub(super) fn ghost_backing(p: &mut Paint, (x, y, w, h): Rect) {
    p.rrect((x, y, w, h), 8.0, palette::unit(palette::BG), 0.96);
}

pub fn paint_spin(soft: &Soft, fb: &mut [u32], lay: Layout, bottom: i32, Scene { entries, groups, items, look }: Scene) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let panel = matches!(lay, Layout::Side { .. });
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if (panel && b.1 + b.3 > bottom) || !lay.shown(b) {
            continue;
        }
        let mid = b.1 as f32 + b.3 as f32 / 2.0;
        let tint = match *e {
            _ if panel => None,
            Entry::Head(g) => Some(group_color(groups[g].color)),
            Entry::Row { grouped: true, .. } => Some(group_color(group_of(entries, k, groups))),
            _ => None,
        };
        let (cx, lit, d) = match *e {
            Entry::Row { win, grouped } if items.win(win).status == Status::Running => {
                let g = match (grouped, panel) {
                    (false, _) => Grouping::No,
                    (true, true) => Grouping::Bar(group_of(entries, k, groups)),
                    (true, false) => Grouping::Tint(group_of(entries, k, groups)),
                };
                ((b.0 + 9) as f32 + 6.5, row_bg(&items.win(win), over_row(look.hover, win), g), 11.0)
            }
            Entry::Pane { win, idx, .. } if items.pane(win, idx).status == Status::Running => {
                let it = items.pane(win, idx);
                ((b.0 + 8) as f32 + 6.5, (WHITE, if it.active { 0.07 } else if over_pane(look.hover, win, idx) { 0.045 } else { 0.0 }), 11.0)
            }
            Entry::Head(g) if groups[g].busy => {
                let cx = if panel { (b.0 + 6) as f32 + 3.5 } else { (b.0 + CHIP_PAD) as f32 + CHIP_DOT as f32 / 2.0 };
                (cx, (group_color(groups[g].color), if look.hover == Some(Part::Head(g)) { 0.14 } else { 0.0 }), 10.0)
            }
            _ => continue,
        };
        let (x, y) = (cx as i32 - 7, mid as i32 - 7);
        soft.clear_rect(fb, ((ox as i32 + x) as usize, (oy as i32 + y) as usize, (ox as i32 + x + 15) as usize, (oy as i32 + y + 15) as usize));
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        if let Some(c) = tint {
            p.shape((x, y, x + 15, y + 15), c, 0.06, &|_, _| 1.0);
        }
        if lit.1 > 0.0 {
            p.shape((x, y, x + 15, y + 15), lit.0, lit.1, &|_, _| 1.0);
        }
        match *e {
            Entry::Head(g) => group_dot(&mut p, cx, mid, &groups[g], look.phase),
            _ => spinner(&mut p, cx, mid, d, palette::unit(palette::ACCENT), 0.28, look.phase),
        }
    }
}

pub(super) fn paint_drag(soft: &Soft, fb: &mut [u32], lay: Layout, Scene { entries, groups, items, look }: Scene, scratch: &mut Vec<u8>) {
    let Some(d) = look.drag else { return };
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    let panel = matches!(lay, Layout::Side { .. });
    let bcw = badge_cw(soft);
    let ghost = lay.grab_box(d.grab).map(|r| (d.at.0, d.at.1, r.2, r.3));
    if let Some(gb) = ghost {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        ghost_backing(&mut p, gb);
        match d.grab {
            Grab::Win(win) => {
                let k = entries.iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win)).unwrap_or(0);
                let group = match entries.get(k) {
                    Some(Entry::Row { grouped: true, .. }) if panel => Grouping::Bar(group_of(entries, k, groups)),
                    Some(Entry::Row { grouped: true, .. }) => Grouping::Tint(group_of(entries, k, groups)),
                    _ => Grouping::No,
                };
                row_shapes(&mut p, gb, &items.win(win), Ink { over: false, cross_hot: false, group, bcw, phase: look.phase, fade: DRAGGED });
            }
            Grab::Group(g) if panel => head_shapes(&mut p, gb, &groups[g], false, look.phase, DRAGGED),
            Grab::Group(g) => chip_shapes(&mut p, gb, &groups[g], false, look.phase, DRAGGED),
        }
        match d.grab {
            Grab::Win(win) => row_text(soft, fb, gb, &items.win(win), false, DRAGGED, scratch),
            Grab::Group(g) if panel => head_text(soft, fb, gb, &groups[g], false, DRAGGED, scratch),
            Grab::Group(g) => chip_text(soft, fb, gb, &groups[g], false, DRAGGED, scratch),
        }
    }
    if let Some(m) = d.target.and_then(|t| lay.mark(t)) {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        paint_mark(&mut p, m, groups, if panel { 7.0 } else { 8.0 });
    }
}

pub fn paint(soft: &Soft, fb: &mut [u32], (x0, y0, w, h): Rect, grid_on_right: bool, title: &str, Scene { entries, groups, items, look }: Scene, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let lay = Layout::Side { x0, y0, w, entries };
    let bottom = y0 + h;
    let bcw = badge_cw(soft);
    let hover = if look.drag.is_some() { None } else { look.hover };
    let ink = |over, cross_hot, group, fade| Ink { over, cross_hot, group, bcw, phase: look.phase, fade };
    let fade_of = |e: Entry| if is_grab(e, look.drag) { DRAGGED } else { 1.0 };
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        let hx = if grid_on_right { x0 + w - 1 } else { x0 };
        for y in y0..bottom {
            p.put(hx, y, WHITE, 0.07);
        }
        plus(&mut p, lay.new_box(), hover == Some(Part::New));
        if let Some(b) = lay.group_box() {
            group_button(&mut p, b, hover == Some(Part::NewGroup));
        }
        for (k, e) in entries.iter().enumerate() {
            let b = lay.rect(k);
            if b.1 + b.3 > bottom {
                break;
            }
            match *e {
                Entry::Head(g) => head_shapes(&mut p, b, &groups[g], hover == Some(Part::Head(g)), look.phase, fade_of(*e)),
                Entry::Row { win, grouped } => {
                    let group = if grouped { Grouping::Bar(group_of(entries, k, groups)) } else { Grouping::No };
                    row_shapes(&mut p, b, &items.win(win), ink(over_row(hover, win), hover == Some(Part::Close(win)), group, fade_of(*e)));
                }
                Entry::Pane { win, idx, grouped } => {
                    pane_shapes(&mut p, b, &items.pane(win, idx), over_pane(hover, win, idx), hover == Some(Part::ClosePane(win, idx)), grouped.then_some(group_of(entries, k, groups)), look.phase)
                }
            }
        }
    }
    let room = lay.new_box().0 - (x0 + 16) - 8;
    soft.ui_cut_text(fb, (x0 + 16, y0 + HEAD_TOP + BTN / 2), title, room, Pen { px: HEAD_PX, c: palette::FAINT, a: 1.0, weight: 400 }, scratch);
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if b.1 + b.3 > bottom {
            break;
        }
        match *e {
            Entry::Head(g) => head_text(soft, fb, b, &groups[g], hover == Some(Part::Head(g)), fade_of(*e), scratch),
            Entry::Row { win, .. } => row_text(soft, fb, b, &items.win(win), over_row(hover, win), fade_of(*e), scratch),
            Entry::Pane { win, idx, .. } => pane_text(soft, fb, b, &items.pane(win, idx), over_pane(hover, win, idx), scratch),
        }
    }
    paint_drag(soft, fb, lay, Scene { entries, groups, items, look }, scratch);
}

pub(super) fn group_of(entries: &[Entry], k: usize, groups: &[GroupItem]) -> u8 {
    entries[..k].iter().rev().find_map(|e| if let Entry::Head(g) = e { Some(groups[*g].color) } else { None }).unwrap_or(0)
}

pub fn paint_top(soft: &Soft, fb: &mut [u32], (x0, x1): (i32, i32), first: usize, Scene { entries, groups, items, look }: Scene, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < fw * fh {
        return;
    }
    let lay = Layout::Top { x0, x1, entries, groups, first };
    let bcw = badge_cw(soft);
    let hover = if look.drag.is_some() { None } else { look.hover };
    let ink = |over, cross_hot, group, fade| Ink { over, cross_hot, group, bcw, phase: look.phase, fade };
    let fade_of = |e: Entry| if is_grab(e, look.drag) { DRAGGED } else { 1.0 };
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        lay.containers(&mut |g, r| {
            if lay.shown(r) {
                p.rrect(r, 11.0, group_color(groups[g].color), 0.06);
            }
        });
        for (k, e) in entries.iter().enumerate() {
            let b = lay.rect(k);
            if !lay.shown(b) {
                continue;
            }
            match *e {
                Entry::Head(g) => chip_shapes(&mut p, b, &groups[g], hover == Some(Part::Head(g)), look.phase, fade_of(*e)),
                Entry::Row { win, grouped } => {
                    let group = if grouped { Grouping::Tint(group_of(entries, k, groups)) } else { Grouping::No };
                    row_shapes(&mut p, b, &items.win(win), ink(over_row(hover, win), hover == Some(Part::Close(win)), group, fade_of(*e)));
                }
                Entry::Pane { .. } => {}
            }
        }
        plus(&mut p, lay.new_box(), hover == Some(Part::New));
    }
    for (k, e) in entries.iter().enumerate() {
        let b = lay.rect(k);
        if !lay.shown(b) {
            continue;
        }
        match *e {
            Entry::Head(g) => chip_text(soft, fb, b, &groups[g], hover == Some(Part::Head(g)), fade_of(*e), scratch),
            Entry::Row { win, .. } => row_text(soft, fb, b, &items.win(win), over_row(hover, win), fade_of(*e), scratch),
            Entry::Pane { .. } => {}
        }
    }
    paint_drag(soft, fb, lay, Scene { entries, groups, items, look }, scratch);
}

pub struct Edit<'a> {
    pub text: &'a str,
    pub caret: usize,
    pub sel: Option<(usize, usize)>,
}

pub(super) const EDIT_H: i32 = 22;

pub const EDIT_PAD: i32 = 7;

pub(super) fn edit_box((x, y, w, h): Rect) -> Rect {
    let left = 9 + 13 + 7;
    (x + left, y + (h - EDIT_H) / 2, (w - left - 5 - CLOSE - 7).max(2 * EDIT_PAD), EDIT_H)
}

pub fn edit_first(caret: usize, room: i32, width: impl Fn(usize, usize) -> i32) -> usize {
    (0..=caret).find(|&k| width(k, caret) <= room).unwrap_or(caret)
}

pub fn edit_scroll(soft: &Soft, text: &str, caret: usize, field_w: i32) -> i32 {
    let at = |k: usize| text.char_indices().nth(k).map_or(text.len(), |(i, _)| i);
    let first = edit_first(caret, field_w - EDIT_PAD - 2, |a, z| soft.ui_width(&text[at(a)..at(z)], TITLE_PX));
    soft.ui_width(&text[..at(first)], TITLE_PX)
}

pub fn paint_rename(soft: &Soft, fb: &mut [u32], lay: Layout, win: usize, ed: &Edit, hover: Option<Part>, scratch: &mut Vec<u8>) {
    let (fw, fh) = soft.fb_size();
    let (ox, oy) = soft.origin();
    let Some(b) = lay.edit_rect(win) else { return };
    if fb.len() < fw * fh {
        return;
    }
    let at = |k: usize| ed.text.char_indices().nth(k).map_or(ed.text.len(), |(i, _)| i);
    let width = |a: usize, z: usize| soft.ui_width(&ed.text[at(a)..at(z)], TITLE_PX);
    let room = b.2 - EDIT_PAD - 2;
    let first = edit_first(ed.caret, room, width);
    let cy = b.1 + b.3 / 2;
    let ch = (TITLE_PX * 1.3).round() as i32;
    let x_of = |k: usize| b.0 + EDIT_PAD + width(first, k.max(first));
    {
        let mut p = Paint { fb: &mut *fb, w: fw, h: fh, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        p.rrect(b, 6.0, [0.0; 3], 0.45);
        p.outline(b, 6.0, WHITE, 0.25);
        if let Some((a, z)) = ed.sel {
            let (xa, xz) = (x_of(a), x_of(z).min(b.0 + b.2 - 2));
            if xz > xa {
                p.rrect((xa, cy - ch / 2, xz - xa, ch), 2.0, palette::unit(palette::ACCENT), 0.30);
            }
        }
        let x = x_of(ed.caret);
        p.shape((x, cy - ch / 2, x + 1, cy - ch / 2 + ch), palette::unit(palette::FG), 1.0, &|_, _| 1.0);
        if !over_row(hover, win)
            && let Some(k) = lay.entries().iter().position(|e| matches!(e, Entry::Row { win: w, .. } if *w == win))
        {
            cross(&mut p, close_box(lay.rect(k)), false);
        }
    }
    let shown = &ed.text[at(first)..];
    soft.ui_cut_text(fb, (b.0 + EDIT_PAD, cy), shown, room, Pen { px: TITLE_PX, c: palette::FG, a: 1.0, weight: 400 }, scratch);
}
