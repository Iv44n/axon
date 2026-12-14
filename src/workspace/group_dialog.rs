use std::{cell::RefCell, rc::Rc, time::Instant};

use crate::{
    ui::field::{self, Edit, Field, H_BOX, Look},
    workspace::groups::{self, FormError, Template, fill},
    base::i18n::{Str, tr},
    term::input::sym,
    ui::list::clipped,
    base::geom::{Rect, inside},
    ui::overlay::{BTN_H, CARD, Click, Clicks, Cx, Cursor, Geo, Ink, Modal, Out, Overlay, PX, PX_HINT, PX_SMALL, PX_TITLE, Text, accent, button, button_width, dim, fg},
    render::paint::{BLACK, Paint, WHITE, seg},
    base::palette::group_color,
    platform::Key,
};

pub const TAG: u32 = 0x4744_4c47;
pub const CMD_SUBMIT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WinRow {
    pub id: u64,
    pub title: String,
    pub place: String,
    pub group: Option<(String, u8)>,
}

pub struct Init {
    pub edit: Option<u32>,
    pub name: String,
    pub color: u8,
    pub wins: Vec<WinRow>,
    pub picked: Vec<u64>,
    pub taken: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submit {
    pub edit: Option<u32>,
    pub name: String,
    pub color: u8,
    pub members: Vec<u64>,
    pub template: Template,
}

pub type Answer = Rc<RefCell<Option<Submit>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Name,
    Colors,
    Members,
    Templates,
    Cancel,
    Create,
}

impl Zone {
    const ALL: [Zone; 6] = [Zone::Name, Zone::Colors, Zone::Members, Zone::Templates, Zone::Cancel, Zone::Create];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    Name,
    Swatch(usize),
    Member(usize),
    Tpl(usize),
    Cancel,
    Create,
}

const CARD_W: i32 = 470;
const HEAD_H: i32 = 43;
const FOOT_H: i32 = 63;
const BODY_TOP: i32 = 4;
const BODY_BOTTOM: i32 = 8;
const SIDE: i32 = 20;
const FIELD_PAD: i32 = 8;
const LABEL_H: i32 = 17;
const LABEL_GAP: i32 = 7;
const NAME_H: i32 = FIELD_PAD + LABEL_H + LABEL_GAP + H_BOX + FIELD_PAD;
const ERR_H: i32 = 21;
const SWATCH: i32 = 24;
const SWATCH_GAP: i32 = 10;
const COLOR_H: i32 = FIELD_PAD + LABEL_H + LABEL_GAP + 30 + FIELD_PAD;
const MEMBERS_BOX: i32 = 150;
const MEMBERS_MIN: i32 = 2 * BOX_PAD + 2 + 2 * ROW_PITCH - 2;
const ROW_H: i32 = 30;
const ROW_PITCH: i32 = 32;
const BOX_PAD: i32 = 4;
const GUTTER: i32 = 10;
const TPL_BOX: i32 = 75;
const TPL_GAP: i32 = 8;
const TPL_H: i32 = FIELD_PAD + LABEL_H + LABEL_GAP + TPL_BOX + FIELD_PAD;
const RED: [f32; 3] = [1.0, 0.553, 0.553];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Plan {
    name: i32,
    err: Option<i32>,
    color: i32,
    members: Option<i32>,
    tpls: Option<i32>,
    total: i32,
}

struct Lay {
    body: Rect,
    name: Rect,
    name_label: i32,
    err: Option<i32>,
    color_label: i32,
    swatch_y: i32,
    members_label: Option<i32>,
    members: Option<Rect>,
    tpl_label: Option<i32>,
    tpls: [Rect; 3],
    cancel: Rect,
    create: Rect,
    foot: i32,
    x: i32,
}

pub struct GroupDialog {
    modal: Modal,
    edit: Option<u32>,
    wins: Vec<WinRow>,
    taken: Vec<String>,
    name: Field,
    color: u8,
    picked: Vec<bool>,
    template: Template,
    error: Option<FormError>,
    zone: Zone,
    cursor: usize,
    scroll: i32,
    list_scroll: i32,
    hover: Hover,
    armed: Hover,
    clicks: Clicks,
    out: Answer,
}

impl GroupDialog {
    pub fn new(init: Init, out: Answer) -> GroupDialog {
        let picked = init.wins.iter().map(|w| init.picked.contains(&w.id)).collect();
        let template = if init.edit.is_none() && !init.wins.iter().any(|w| init.picked.contains(&w.id)) { Template::One } else { Template::None };
        let mut name = Field::new(groups::NAME_MAX, tr(Str::OvFieldNameHint));
        name.set(&init.name);
        name.select_all();
        GroupDialog {
            modal: Modal::new(CARD_W, 0),
            edit: init.edit,
            wins: init.wins,
            taken: init.taken,
            name,
            color: init.color % groups::COLORS as u8,
            picked,
            template,
            error: None,
            zone: Zone::Name,
            cursor: 0,
            scroll: 0,
            list_scroll: 0,
            hover: Hover::None,
            armed: Hover::None,
            clicks: Clicks::default(),
            out,
        }
    }

    pub fn is_edit(&self) -> bool {
        self.edit.is_some()
    }

    #[cfg(test)]
    pub fn error(&self) -> Option<FormError> {
        self.error
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        self.name.text()
    }

    #[cfg(test)]
    pub fn color(&self) -> u8 {
        self.color
    }

    #[cfg(test)]
    pub fn template(&self) -> Template {
        self.template
    }

    pub fn members(&self) -> Vec<u64> {
        self.wins.iter().zip(&self.picked).filter(|(_, on)| **on).map(|(w, _)| w.id).collect()
    }

    pub fn total(&self) -> usize {
        self.picked.iter().filter(|&&on| on).count() + self.template.count()
    }

    fn zones(&self) -> impl Iterator<Item = Zone> + '_ {
        Zone::ALL.into_iter().filter(|z| !(self.is_edit() && matches!(z, Zone::Members | Zone::Templates)))
    }

    fn step_zone(&mut self, d: isize) {
        let zs: Vec<Zone> = self.zones().collect();
        let i = zs.iter().position(|&z| z == self.zone).unwrap_or(0) as isize;
        self.zone = zs[(i + d).rem_euclid(zs.len() as isize) as usize];
    }

    fn submit(&mut self) -> Out {
        let taken: Vec<&str> = self.taken.iter().map(String::as_str).collect();
        let members = self.members();
        match groups::check(self.name.text(), &taken, members.len(), self.template.count(), self.is_edit()) {
            Ok(name) => {
                *self.out.borrow_mut() = Some(Submit { edit: self.edit, name, color: self.color, members: if self.is_edit() { Vec::new() } else { members }, template: if self.is_edit() { Template::None } else { self.template } });
                Out::Run(CMD_SUBMIT)
            }
            Err(e) => {
                self.error = Some(e);
                if e != FormError::NothingChosen {
                    self.zone = Zone::Name;
                }
                Out::Redraw
            }
        }
    }

    fn toggle(&mut self, i: usize) {
        if let Some(on) = self.picked.get_mut(i) {
            *on = !*on;
            self.error = None;
        }
    }

    fn pick_template(&mut self, t: Template) {
        self.template = t;
        self.error = None;
    }

    fn bh(&self, card_h: i32) -> i32 {
        if self.is_edit() { MEMBERS_BOX } else { (MEMBERS_BOX - (self.natural_h() - card_h).max(0)).clamp(MEMBERS_MIN, MEMBERS_BOX) }
    }

    fn plan(&self, bh: i32) -> Plan {
        let mut y = BODY_TOP;
        let name = y;
        y += NAME_H;
        let err = self.error.map(|_| y);
        if err.is_some() {
            y += ERR_H;
        }
        let color = y;
        y += COLOR_H;
        let (members, tpls) = if self.is_edit() {
            (None, None)
        } else {
            let m = y;
            y += FIELD_PAD + LABEL_H + LABEL_GAP + bh + FIELD_PAD;
            let t = y;
            y += TPL_H;
            (Some(m), Some(t))
        };
        Plan { name, err, color, members, tpls, total: y + BODY_BOTTOM }
    }

    fn natural_h(&self) -> i32 {
        2 + HEAD_H + self.plan(MEMBERS_BOX).total + FOOT_H
    }

    fn frame(&self) -> Modal {
        Modal { h: self.natural_h(), ..self.modal }
    }

    fn view_h(card_h: i32) -> i32 {
        (card_h - 2 - HEAD_H - FOOT_H).max(0)
    }

    fn max_scroll(&self, card_h: i32) -> i32 {
        (self.plan(self.bh(card_h)).total - GroupDialog::view_h(card_h)).max(0)
    }

    fn list_content(&self) -> i32 {
        (self.wins.len() as i32 * ROW_PITCH - 2).max(0)
    }

    fn list_view(bh: i32) -> i32 {
        bh - 2 - 2 * BOX_PAD
    }

    fn list_max(&self, bh: i32) -> i32 {
        (self.list_content() - GroupDialog::list_view(bh)).max(0)
    }

    fn overflows(&self, bh: i32) -> bool {
        self.list_content() > GroupDialog::list_view(bh)
    }

    fn lay(&self, card: Rect, t: &Text) -> Lay {
        let bh = self.bh(card.3);
        let pl = self.plan(bh);
        let (x, y, w, h) = card;
        let (cx, cw) = (x + 1 + SIDE, w - 2 - 2 * SIDE);
        let scroll = self.scroll.clamp(0, self.max_scroll(h));
        let top = y + 1 + HEAD_H - scroll;
        let body = (x + 1, y + 1 + HEAD_H, w - 2, GroupDialog::view_h(h));
        let tw = (cw - 2 * TPL_GAP) / 3;
        let tpl_y = pl.tpls.map_or(0, |o| top + o + FIELD_PAD + LABEL_H + LABEL_GAP);
        let tpls = [0, 1, 2].map(|i| (cx + i * (tw + TPL_GAP), tpl_y, if i == 2 { cw - 2 * (tw + TPL_GAP) } else { tw }, TPL_BOX));
        let foot = y + h - 1 - FOOT_H;
        let (cancel_l, create_l) = (tr(Str::Cancel), if self.is_edit() { tr(Str::GroupSave) } else { tr(Str::OvCreateGroup) });
        let (cwid, pwid) = (button_width(t, cancel_l), button_width(t, create_l));
        let by = foot + 1 + 14;
        let right = x + w - 1 - SIDE;
        Lay {
            body,
            name: (cx, top + pl.name + FIELD_PAD + LABEL_H + LABEL_GAP, cw, H_BOX),
            name_label: top + pl.name + FIELD_PAD + LABEL_H / 2,
            err: pl.err.map(|o| top + o + LABEL_H / 2),
            color_label: top + pl.color + FIELD_PAD + LABEL_H / 2,
            swatch_y: top + pl.color + FIELD_PAD + LABEL_H + LABEL_GAP + 2,
            members_label: pl.members.map(|o| top + o + FIELD_PAD + LABEL_H / 2),
            members: pl.members.map(|o| (cx, top + o + FIELD_PAD + LABEL_H + LABEL_GAP, cw, bh)),
            tpl_label: pl.tpls.map(|o| top + o + FIELD_PAD + LABEL_H / 2),
            tpls,
            cancel: (right - pwid - 8 - cwid, by, cwid, BTN_H),
            create: (right - pwid, by, pwid, BTN_H),
            foot,
            x: cx,
        }
    }

    fn swatch(l: &Lay, i: usize) -> Rect {
        (l.x + 2 + i as i32 * (SWATCH + SWATCH_GAP), l.swatch_y, SWATCH, SWATCH)
    }

    fn rows_at(&self, m: Rect) -> (i32, i32) {
        let ls = self.list_scroll.clamp(0, self.list_max(m.3));
        (m.1 + 1 + BOX_PAD - ls, m.2 - 2 - 2 * BOX_PAD - if self.overflows(m.3) { GUTTER } else { 0 })
    }

    fn member_rect(&self, m: Rect, i: usize) -> Rect {
        let (y0, w) = self.rows_at(m);
        (m.0 + 1 + BOX_PAD, y0 + i as i32 * ROW_PITCH, w, ROW_H)
    }

    fn hit(&self, l: &Lay, x: f32, y: f32) -> Hover {
        if inside(l.cancel, x, y) {
            return Hover::Cancel;
        }
        if inside(l.create, x, y) {
            return Hover::Create;
        }
        if !inside(l.body, x, y) {
            return Hover::None;
        }
        if inside(l.name, x, y) {
            return Hover::Name;
        }
        if let Some(i) = (0..groups::COLORS).find(|&i| inside(GroupDialog::swatch(l, i), x, y)) {
            return Hover::Swatch(i);
        }
        if let Some(m) = l.members.filter(|&m| inside(m, x, y)) {
            let inner = (m.0 + 1, m.1 + 1, m.2 - 2, m.3 - 2);
            if let Some(i) = (0..self.wins.len()).find(|&i| inside(self.member_rect(m, i), x, y) && inside(inner, x, y)) {
                return Hover::Member(i);
            }
        }
        if self.edit.is_none()
            && let Some(i) = (0..3).find(|&i| inside(l.tpls[i], x, y))
        {
            return Hover::Tpl(i);
        }
        Hover::None
    }

    fn reveal(&mut self, off: i32, h: i32, card_h: i32) {
        let view = GroupDialog::view_h(card_h);
        if off < self.scroll {
            self.scroll = off;
        } else if off + h > self.scroll + view {
            self.scroll = off + h - view;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll(card_h));
    }

    fn follow(&mut self, g: Geo) {
        let card_h = self.frame().rect(g).3;
        let bh = self.bh(card_h);
        let pl = self.plan(bh);
        match self.zone {
            Zone::Name => self.reveal(pl.name - BODY_TOP, NAME_H + BODY_TOP, card_h),
            Zone::Colors => self.reveal(pl.color, COLOR_H, card_h),
            Zone::Members => {
                if let Some(o) = pl.members {
                    self.reveal(o, FIELD_PAD + LABEL_H + LABEL_GAP + bh + FIELD_PAD, card_h);
                }
                let (top, bottom) = (self.cursor as i32 * ROW_PITCH, self.cursor as i32 * ROW_PITCH + ROW_H);
                let view = GroupDialog::list_view(bh);
                if top < self.list_scroll {
                    self.list_scroll = top;
                } else if bottom > self.list_scroll + view {
                    self.list_scroll = bottom - view;
                }
                self.list_scroll = self.list_scroll.clamp(0, self.list_max(bh));
            }
            Zone::Templates => {
                if let Some(o) = pl.tpls {
                    self.reveal(o, TPL_H + BODY_BOTTOM, card_h);
                }
            }
            Zone::Cancel | Zone::Create => {}
        }
    }

    #[cfg(test)]
    pub fn shown(mut self) -> GroupDialog {
        self.modal.fade = crate::ui::overlay::Fade::full();
        self
    }

    #[cfg(test)]
    pub fn with_error(mut self, e: FormError) -> GroupDialog {
        self.error = Some(e);
        self
    }

    #[cfg(test)]
    pub fn at(mut self, z: Zone) -> GroupDialog {
        self.zone = z;
        self
    }

    #[cfg(test)]
    pub fn over(mut self, h: Hover) -> GroupDialog {
        self.hover = h;
        self
    }

    #[cfg(test)]
    pub fn with_template(mut self, t: Template) -> GroupDialog {
        self.template = t;
        self
    }

    #[cfg(test)]
    pub fn with_color(mut self, c: u8) -> GroupDialog {
        self.color = c;
        self
    }

    #[cfg(test)]
    pub fn with_name(mut self, s: &str) -> GroupDialog {
        self.name.set(s);
        self
    }

    #[cfg(test)]
    pub fn scrolled_list(mut self, px: i32) -> GroupDialog {
        self.list_scroll = px.max(0);
        self
    }
}

pub fn wrap2(s: &str, max: i32, width: &dyn Fn(&str) -> i32) -> [String; 2] {
    if width(s) <= max {
        return [s.to_string(), String::new()];
    }
    let mut first = String::new();
    let mut rest = s;
    for (i, c) in s.char_indices() {
        if c == ' ' && width(&s[..i]) <= max {
            (first, rest) = (s[..i].to_string(), s[i + 1..].trim_start());
        } else if width(&s[..i]) > max {
            break;
        }
    }
    if first.is_empty() {
        return [crate::ui::overlay::fit(s, max, width).into_owned(), String::new()];
    }
    [first, crate::ui::overlay::fit(rest, max, width).into_owned()]
}

impl Overlay for GroupDialog {
    fn key(&mut self, k: &Key, cx: &Cx) -> Out {
        match k.sym {
            sym::TAB | sym::ISO_LEFT_TAB => {
                self.step_zone(if k.mods.shift || k.sym == sym::ISO_LEFT_TAB { -1 } else { 1 });
                self.follow(cx.g);
                return Out::Redraw;
            }
            sym::RETURN | sym::KP_ENTER => return if self.zone == Zone::Cancel { Out::Close } else { self.submit() },
            _ => {}
        }
        let next = |i: usize, n: usize, d: isize| (i as isize + d).rem_euclid(n.max(1) as isize) as usize;
        let d = match k.sym {
            sym::LEFT | sym::UP | sym::KP_LEFT | sym::KP_UP => -1,
            sym::RIGHT | sym::DOWN | sym::KP_RIGHT | sym::KP_DOWN => 1,
            _ => 0,
        };
        match self.zone {
            Zone::Name => match self.name.key(k) {
                Edit::Ignored | Edit::Same => Out::None,
                Edit::Moved => Out::Redraw,
                Edit::Changed => {
                    self.error = None;
                    Out::Redraw
                }
                Edit::Paste => Out::Paste,
                Edit::Copy(t) => Out::Copy(t),
                Edit::Cut(t) => {
                    self.error = None;
                    Out::Copy(t)
                }
            },
            Zone::Colors if d != 0 => {
                self.color = next(self.color as usize, groups::COLORS, d) as u8;
                Out::Redraw
            }
            Zone::Templates if d != 0 => {
                let i = Template::ALL.iter().position(|&t| t == self.template).unwrap_or(0);
                self.pick_template(Template::ALL[next(i, 3, d)]);
                Out::Redraw
            }
            Zone::Members if d != 0 || matches!(k.sym, sym::HOME | sym::END | sym::KP_HOME | sym::KP_END) => {
                let last = self.wins.len().saturating_sub(1);
                self.cursor = match k.sym {
                    sym::HOME | sym::KP_HOME => 0,
                    sym::END | sym::KP_END => last,
                    _ => (self.cursor as isize + d).clamp(0, last as isize) as usize,
                };
                self.follow(cx.g);
                Out::Redraw
            }
            Zone::Members if k.sym == sym::SPACE => {
                self.toggle(self.cursor);
                Out::Redraw
            }
            Zone::Cancel if k.sym == sym::SPACE => Out::Close,
            Zone::Create if k.sym == sym::SPACE => self.submit(),
            _ => Out::None,
        }
    }

    fn paste(&mut self, text: &str, _: &Cx) -> Out {
        if self.zone == Zone::Name && self.name.insert(text) {
            self.error = None;
            Out::Redraw
        } else {
            Out::None
        }
    }

    fn pointer(&mut self, x: f32, y: f32, cx: &Cx) -> Out {
        let card = self.frame().rect(cx.g);
        let l = self.lay(card, cx.text);
        let over = self.hit(&l, x, y);
        let mut out = if std::mem::replace(&mut self.hover, over) != over { Out::Redraw } else { Out::None };
        if self.name.dragging() && self.name.drag_at(x, l.name, Look::Box, cx.text) {
            out = Out::Redraw;
        }
        out
    }

    fn button(&mut self, c: Click, cx: &Cx) -> Out {
        let card = self.frame().rect(cx.g);
        let l = self.lay(card, cx.text);
        let on = self.hit(&l, c.x, c.y);
        if !c.pressed {
            self.name.release();
            let armed = std::mem::replace(&mut self.armed, Hover::None);
            return match (armed, on) {
                (Hover::Cancel, Hover::Cancel) => Out::Close,
                (Hover::Create, Hover::Create) => self.submit(),
                _ => Out::None,
            };
        }
        match on {
            Hover::Name => {
                self.zone = Zone::Name;
                let clicks = self.clicks.press(c.time);
                self.name.press_at(c.x, l.name, Look::Box, cx.text, clicks, false);
            }
            Hover::Swatch(i) => {
                self.color = i as u8;
                self.zone = Zone::Colors;
            }
            Hover::Member(i) => {
                self.cursor = i;
                self.zone = Zone::Members;
                self.toggle(i);
            }
            Hover::Tpl(i) => {
                self.zone = Zone::Templates;
                self.pick_template(Template::ALL[i]);
            }
            Hover::Cancel | Hover::Create => {
                self.armed = on;
                self.zone = if on == Hover::Cancel { Zone::Cancel } else { Zone::Create };
            }
            Hover::None => return Out::None,
        }
        Out::Redraw
    }

    fn scroll(&mut self, dy: f32, x: f32, y: f32, cx: &Cx) -> Out {
        let card = self.frame().rect(cx.g);
        let l = self.lay(card, cx.text);
        let before = (self.scroll, self.list_scroll);
        if let Some(m) = l.members.filter(|&m| inside(m, x, y) && self.overflows(m.3)) {
            self.list_scroll = (self.list_scroll + dy.round() as i32).clamp(0, self.list_max(m.3));
        } else {
            self.scroll = (self.scroll + dy.round() as i32).clamp(0, self.max_scroll(card.3));
        }
        if before != (self.scroll, self.list_scroll) { Out::Redraw } else { Out::None }
    }

    fn contains(&self, x: f32, y: f32, cx: &Cx) -> bool {
        self.frame().contains(cx.g, x, y)
    }

    fn cursor(&self, x: f32, y: f32, cx: &Cx) -> Cursor {
        let card = self.frame().rect(cx.g);
        match self.hit(&self.lay(card, cx.text), x, y) {
            Hover::None => Cursor::Default,
            Hover::Name => Cursor::Text,
            _ => Cursor::Pointer,
        }
    }

    fn step(&mut self, now: Instant) -> bool {
        self.modal.fade.step(now)
    }

    fn draw(&self, p: &mut Paint, cx: &Cx) {
        let t = cx.text;
        let (x, y, w, h) = self.frame().paint(p, cx.g);
        let l = self.lay((x, y, w, h), t);
        let cy = y + 1 + 18 + 10;
        let (title, hint) = if self.is_edit() { (tr(Str::GroupEdit), tr(Str::GroupEditHint)) } else { (tr(Str::OvDialogTitle), tr(Str::OvDialogHint)) };
        t.draw(p, l.x, cy, title, Ink::new(PX_TITLE, fg()).bold());
        t.draw(p, x + w - 1 - SIDE - t.width(hint, PX_HINT), cy + 1, hint, Ink::new(PX_HINT, dim()));
        {
            let mut b = clipped(p, l.body.1, l.body.1 + l.body.3);
            self.draw_body(&mut b, t, &l);
        }
        p.shape((x + 1, l.foot, x + w - 1, l.foot + 1), WHITE, 0.07, &|_, _| 1.0);
        if !self.is_edit() {
            let n = self.total();
            let sum = fill("{} {}", &[&n.to_string(), tr(if n == 1 { Str::WinOne } else { Str::WinMany })]);
            t.draw(p, l.x, l.cancel.1 + BTN_H / 2, &sum, Ink::new(PX_HINT, dim()));
        }
        button(p, t, l.cancel, tr(Str::Cancel), false, self.hover == Hover::Cancel || self.zone == Zone::Cancel);
        button(p, t, l.create, if self.is_edit() { tr(Str::GroupSave) } else { tr(Str::OvCreateGroup) }, true, self.hover == Hover::Create || self.zone == Zone::Create);
    }
}

impl GroupDialog {
    fn draw_body(&self, p: &mut Paint, t: &Text, l: &Lay) {
        let label = |p: &mut Paint, cy: i32, s: &str| t.draw(p, l.x, cy, s, Ink::new(PX_HINT, dim()));
        label(p, l.name_label, tr(Str::OvFieldName));
        field::paint(p, t, &self.name, l.name, Look::Box, self.zone == Zone::Name);
        if let (Some(cy), Some(e)) = (l.err, self.error) {
            let s = tr(match e {
                FormError::NameEmpty => Str::ErrNameEmpty,
                FormError::NameTaken => Str::ErrNameTaken,
                FormError::NothingChosen => Str::ErrNothing,
            });
            t.draw(p, l.x, cy, s, Ink::new(PX_HINT, RED));
        }
        label(p, l.color_label, tr(Str::GroupColor));
        for i in 0..groups::COLORS {
            let (sx, sy, _, _) = GroupDialog::swatch(l, i);
            let (cx, cy) = ((sx + SWATCH / 2) as f32, (sy + SWATCH / 2) as f32);
            let c = group_color(i as u8);
            if i == self.color as usize {
                p.disc(cx, cy, 16.0, c, 1.0);
                p.disc(cx, cy, 14.0, CARD, 1.0);
                p.disc(cx, cy, 12.0, c, 1.0);
            } else {
                p.disc(cx, cy, if self.hover == Hover::Swatch(i) { 13.2 } else { 12.0 }, c, 1.0);
                p.ring(cx, cy, 11.5, 1.0, WHITE, 0.20);
            }
        }
        if let (Some(cy), Some(m)) = (l.members_label, l.members) {
            label(p, cy, tr(Str::GroupWindows));
            self.draw_members(p, t, m);
        }
        if let Some(cy) = l.tpl_label {
            label(p, cy, tr(Str::GroupNewWindows));
            let items = [(tr(Str::TplNone), tr(Str::TplNoneHint)), (tr(Str::TplOne), tr(Str::TplOneHint)), (tr(Str::TplDev), tr(Str::TplDevHint))];
            for (i, (title, hint)) in items.into_iter().enumerate() {
                let (x, y, w, h) = l.tpls[i];
                let on = self.template == Template::ALL[i];
                if on {
                    p.rrect((x, y, w, h), 10.0, accent(), 0.09);
                    p.outline((x, y, w, h), 10.0, accent(), 0.55);
                } else {
                    p.rrect((x, y, w, h), 10.0, WHITE, 0.025);
                    p.outline((x, y, w, h), 10.0, WHITE, if self.hover == Hover::Tpl(i) { 0.16 } else { 0.07 });
                }
                let room = w - 2 - 20;
                t.draw(p, x + 11, y + 20, title, Ink::new(PX, fg()).bold());
                let lines = wrap2(hint, room, &|s| t.width(s, PX_SMALL));
                for (n, line) in lines.iter().filter(|s| !s.is_empty()).enumerate() {
                    t.draw(p, x + 11, y + 40 + n as i32 * 16, line, Ink::new(PX_SMALL, dim()));
                }
            }
        }
    }

    fn draw_members(&self, p: &mut Paint, t: &Text, m: Rect) {
        let (x, y, w, h) = m;
        p.rrect((x, y, w, h), 10.0, BLACK, 0.25);
        p.outline((x, y, w, h), 10.0, WHITE, 0.07);
        let mut b = clipped(p, y + 1, y + h - 1);
        for (i, row) in self.wins.iter().enumerate() {
            let r = self.member_rect(m, i);
            if r.1 + r.3 < y || r.1 > y + h {
                continue;
            }
            let (rx, ry, rw, rh) = r;
            let cy = ry + rh / 2;
            let lit = self.hover == Hover::Member(i) || (self.zone == Zone::Members && self.cursor == i);
            if lit {
                b.rrect((rx, ry, rw, rh), 7.0, WHITE, 0.05);
            }
            let on = self.picked[i];
            let (bx, by) = (rx + 8, cy - 8);
            if on {
                b.rrect((bx, by, 16, 16), 5.0, accent(), 1.0);
                let (mx, my) = (bx as f32 + 8.0, cy as f32);
                let dark = [0.102, 0.075, 0.031];
                b.shape((bx, by, bx + 16, by + 16), dark, 1.0, &|px, py| (1.1 - seg(px, py, (mx - 3.6, my + 0.2), (mx - 1.0, my + 2.8)).min(seg(px, py, (mx - 1.0, my + 2.8), (mx + 3.8, my - 2.6)))).clamp(0.0, 1.0));
            } else {
                b.outline((bx, by, 16, 16), 5.0, [0.353, 0.353, 0.384], 1.0);
            }
            let mut right = rx + rw - 8;
            if let Some((g, c)) = &row.group {
                let name = t.fit(g, 11.0, 90);
                let bw = t.width(&name, 11.0) + 14;
                let gc = group_color(*c);
                b.rrect((right - bw, cy - 9, bw, 18), 6.0, gc, 0.22);
                let text = [0, 1, 2].map(|i| gc[i] * 0.8 + 0.2);
                t.draw(&mut b, right - bw + 7, cy, &name, Ink::new(11.0, text));
                right -= bw + 10;
            }
            let tx = rx + 8 + 16 + 10;
            let title = t.fit(&row.title, PX, (right - tx).max(0));
            t.draw(&mut b, tx, cy, &title, Ink::new(PX, fg()).medium());
            let mx = tx + t.width(&title, PX) + 10;
            if right - mx > 24 {
                let meta = t.fit(&row.place, PX_SMALL, right - mx);
                t.draw(&mut b, mx, cy, &meta, Ink::new(PX_SMALL, dim()));
            }
        }
        if self.overflows(h) {
            let (view, content) = (GroupDialog::list_view(h), self.list_content());
            let th = (view * view / content).max(24);
            let ty = y + 1 + BOX_PAD + (view - th) * self.list_scroll.clamp(0, self.list_max(h)) / self.list_max(h).max(1);
            b.rrect((x + w - 1 - 7, ty, 4, th), 2.0, [0.165, 0.165, 0.180], 1.0);
        }
    }
}

#[cfg(test)]
mod tests;
