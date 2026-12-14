use super::*;

pub(super) const BACKDROP: f32 = 0.985;

pub(super) fn backdrop(p: &mut Paint, (x, y, w, h): Rect, g: Geo) {
    let bg = palette::unit(palette::BG);
    let r = if g.square { 0 } else { chrome::RADIUS as i32 };
    if y + h >= g.h && r > 0 {
        let edge = y + h - r;
        fill(p, x, y, w, edge - y, bg, BACKDROP);
        let (ww, wh, rf) = (g.w as f32, g.h as f32, r as f32);
        p.shape(x, edge, x + w, y + h, bg, BACKDROP, &|px, py| if py < wh - rf { 1.0 } else { (0.5 - rounded_rect(px, py, ww, wh, rf)).clamp(0.0, 1.0) });
    } else {
        fill(p, x, y, w, h, bg, BACKDROP);
    }
}

pub(super) fn slab(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let r = r.min(h / 2).min(w / 2);
    if w <= 0 || h <= 0 {
        return;
    }
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let cov = |px: f32, py: f32| (0.5 - rounded_rect(px - fx, py - fy, fw, fh, r as f32)).clamp(0.0, 1.0);
    fill(p, x, y + r, w, h - 2 * r, c, a);
    p.shape(x, y, x + w, y + r, c, a, &cov);
    p.shape(x, y + h - r, x + w, y + h, c, a, &cov);
}

pub(super) fn frame(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let r = r.min(h / 2).min(w / 2);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let line = |px: f32, py: f32| {
        let d = rounded_rect(px - fx, py - fy, fw, fh, r as f32);
        (0.5 - d).clamp(0.0, 1.0) * (d + 1.5).clamp(0.0, 1.0)
    };
    for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
        p.shape(cx, cy, cx + r, cy + r, c, a, &line);
    }
    fill(p, x + r, y, w - 2 * r, 1, c, a);
    fill(p, x + r, y + h - 1, w - 2 * r, 1, c, a);
    fill(p, x, y + r, 1, h - 2 * r, c, a);
    fill(p, x + w - 1, y + r, 1, h - 2 * r, c, a);
}

pub(super) fn dashed(p: &mut Paint, (x, y, w, h): Rect, r: i32, c: [f32; 3], a: f32) {
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let line = |px: f32, py: f32| {
        let d = rounded_rect(px - fx, py - fy, fw, fh, r as f32);
        (0.5 - d).clamp(0.0, 1.0) * (d + 1.5).clamp(0.0, 1.0)
    };
    for (cx, cy) in [(x, y), (x + w - r, y), (x, y + h - r), (x + w - r, y + h - r)] {
        p.shape(cx, cy, cx + r, cy + r, c, a, &line);
    }
    let mut at = x + r;
    while at < x + w - r {
        let len = 6.min(x + w - r - at);
        fill(p, at, y, len, 1, c, a);
        fill(p, at, y + h - 1, len, 1, c, a);
        at += 10;
    }
    let mut at = y + r;
    while at < y + h - r {
        let len = 6.min(y + h - r - at);
        fill(p, x, at, 1, len, c, a);
        fill(p, x + w - 1, at, 1, len, c, a);
        at += 10;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn ghost(p: &mut Paint, t: &Text, (x, y, w, h): Rect, icon: Icon, label: Option<&str>, px: f32, lit: bool, r: f32) {
    if lit {
        p.rrect(x, y, w, h, r, WHITE, 0.07);
    }
    p.outline(x, y, w, h, r, WHITE, 0.07);
    let ink = if lit { fg() } else { dim() };
    let cy = y + h / 2;
    match label {
        Some(l) => {
            icons::paint(p, icon, (x + 1 + 9) as f32 + 7.0, cy as f32, 14.0, 1.5, ink, 1.0);
            t.draw(p, x + 1 + 9 + 14 + 6, cy, l, Ink::new(px, ink));
        }
        None => icons::paint(p, icon, (x + w / 2) as f32, cy as f32, 14.0, 1.5, ink, 1.0),
    }
}

pub(super) struct CardState {
    pub(super) over: bool,
    pub(super) close_lit: bool,
    pub(super) selected: bool,
    pub(super) closable: bool,
    pub(super) hue: Option<u8>,
}

pub(super) fn paint_card(p: &mut Paint, t: &Text, r: Rect, c: &Card, active: bool, s: &CardState, number: usize) {
    let (x, y, w, _) = r;
    slab(p, r, 12, CARD_BG, 1.0);
    if active {
        frame(p, (x - 1, y - 1, w + 2, r.3 + 2), 13, accent(), 0.25);
        frame(p, r, 12, accent(), 0.70);
    } else {
        frame(p, r, 12, WHITE, if s.selected { 0.34 } else if s.over { 0.18 } else { 0.07 });
        if s.selected {
            frame(p, (x - 1, y - 1, w + 2, r.3 + 2), 13, WHITE, 0.08);
        }
    }
    let fy = y + 1 + PREV_H;
    fill(p, x + 1, fy, w - 2, 1, WHITE, 0.07);
    let cy = fy + 1 + 9 + 9;
    status_icon(p, c.status, (x + 19) as f32, cy as f32, active);
    let close = (x + w - 1 - 10 - 18, cy - 9, 18, 18);
    if s.over && s.closable {
        if s.close_lit {
            p.rrect(close.0, close.1, close.2, close.3, 5.0, WHITE, 0.12);
        }
        icons::paint(p, Icon::Cross, (close.0 + 9) as f32, cy as f32, 12.0, 1.6, if s.close_lit { fg() } else { dim() }, 1.0);
    }
    let mut right = close.0 - 8;
    let mut buf = [0u8; 20];
    if number < 9 {
        let n = overlay::dec(number + 1, &mut buf);
        let kw = kbd_width(t, Cap::Text(n));
        kbd(p, t, right - kw, cy, Cap::Text(n), 1.0);
        right -= kw + 8;
    }
    if c.panes > 1 {
        let n = overlay::dec(c.panes as usize, &mut buf);
        let bw = t.width(n, PX_KBD) + 10;
        p.rrect(right - bw, cy - 8, bw, 16, 5.0, WHITE, 0.07);
        t.draw(p, right - bw + 5, cy, n, Ink::new(PX_KBD, dim()));
        right -= bw + 8;
    }
    if c.unread && !c.current {
        p.disc((right - 3) as f32, cy as f32, 3.0, palette::unit(palette::CYAN), 1.0);
        right -= 6 + 8;
    }
    let title = t.fit(&c.title, PX, (right - (x + 35)).max(20));
    t.draw(p, x + 35, cy, &title, Ink::new(PX, fg()).medium());
    if !c.meta.is_empty() {
        let meta = t.fit(&c.meta, PX_SMALL, w - 2 - 24);
        t.draw(p, x + 12, fy + FOOT_H + 8, &meta, Ink::new(PX_SMALL, dim()));
    }
    let _ = s.hue;
}

pub(super) fn status_icon(p: &mut Paint, st: Status, cx: f32, cy: f32, active: bool) {
    match st {
        Status::Idle => icons::paint(p, Icon::Prompt, cx, cy, 14.0, 1.5, if active { accent() } else { dim() }, 1.0),
        Status::Running => {
            let a = accent();
            p.shape(cx as i32 - 8, cy as i32 - 8, cx as i32 + 9, cy as i32 + 9, a, 1.0, &|px, py| {
                let (dx, dy) = (px - cx, py - cy);
                let ring = (0.9 - (dx.hypot(dy) - 5.0).abs()).clamp(0.0, 1.0);
                if dx >= 0.0 && dy <= 0.0 { ring } else { ring * 0.28 }
            });
        }
        Status::Agent(a, s) => icons::agent(p, a, s, cx, cy, 16.0, 1.0),
        Status::Remote => p.disc(cx, cy, 4.0, palette::unit(palette::CYAN), 1.0),
        Status::Failed => p.disc(cx, cy, 3.5, palette::unit(palette::RED), 1.0),
    }
}

pub(super) fn paint_tile(p: &mut Paint, t: &Text, r: Rect, lit: bool) {
    let (x, y, w, h) = r;
    let ink = if lit { accent() } else { dim() };
    if lit {
        slab(p, r, 14, accent(), 0.06);
        dashed(p, r, 14, accent(), 0.7);
    } else {
        dashed(p, r, 14, WHITE, 0.14);
    }
    let title = tr(Str::OvBtnNewGroup);
    let tw = 14 + 6 + t.width(title, PX);
    let tx = x + (w - tw) / 2;
    let cy = y + 1 + (h - 2) / 4;
    icons::paint(p, Icon::Plus, (tx + 7) as f32, cy as f32, 14.0, 1.5, ink, 1.0);
    t.draw(p, tx + 14 + 6, cy, title, Ink::new(PX, ink).bold());
    let hint = tr(Str::OvTileHint);
    t.draw(p, x + (w - t.width(hint, PX_HINT)) / 2, y + 1 + (h - 2) * 3 / 4, hint, Ink::new(PX_HINT, ink).alpha(0.8));
}

impl Overview {
    pub(super) fn paint_section(&self, p: &mut Paint, t: &Text, s: &Sec, r: Rect) {
        let (x, y, w, _) = r;
        let group = s.group.and_then(|g| self.groups.get(g));
        if let Some(g) = group {
            slab(p, r, 14, group_color(g.color), 0.05);
        }
        if self.drop == Some(Drop::Section(s.group)) {
            let c = group.map_or_else(accent, |g| group_color(g.color));
            slab(p, r, 14, c, if group.is_some() { 0.05 } else { 0.10 });
            dashed(p, r, 14, c, 0.7);
        }
        let cy = y + 1 + SEC_PAD + SEC_HEAD / 2;
        let mut at = x + 1 + SEC_PAD;
        let add = s.group.map(|_| self.add_box(t, r));
        let limit = add.map_or(x + w - 1 - SEC_PAD, |b| b.0 - 10);
        match group {
            Some(g) => {
                let (chip, name) = self.chip(t, r, g);
                let lit = s.group.is_some_and(|i| self.over == Some(Hit::Chip(i)));
                if lit {
                    slab(p, chip, 8, group_color(g.color), 0.14);
                }
                p.disc((at + 9) as f32 + 4.0, cy as f32, 4.0, group_color(g.color), 1.0);
                t.draw(p, at + 9 + 8 + 6, cy, &name, Ink::new(PX, if lit { fg() } else { dim() }).medium());
                at += chip.2;
            }
            None => {
                let l = tr(Str::OvLoose);
                t.draw(p, at, cy, l, Ink::new(PX, dim()).bold());
                at += t.width(l, PX);
            }
        }
        let n = self.section_count(s.group);
        let mut buf = self.scratch.borrow_mut();
        buf.clear();
        let _ = write!(buf, "{n} {}", if n == 1 { tr(Str::OvWindow1) } else { tr(Str::OvWindowsN) });
        if at + 10 + t.width(&buf, PX_HINT) <= limit {
            t.draw(p, at + 10, cy + 1, &buf, Ink::new(PX_HINT, dim()));
        }
        if let (Some(g), Some(b)) = (s.group, add) {
            ghost(p, t, b, Icon::Plus, Some(tr(Str::OvBtnAdd)), PX_HINT, self.over == Some(Hit::Add(g)), 8.0);
        }
    }
}
