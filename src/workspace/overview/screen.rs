use super::*;

pub(super) const DRAG_PX: f32 = 5.0;

pub(super) const DRAGGED: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drag {
    pub(super) id: u32,
    pub(super) from: (f32, f32),
    pub(super) moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drop {
    Section(Option<usize>),
    Tile,
}

impl Overlay for Overview {
    fn key(&mut self, k: &Key, _: &Cx) -> Out {
        if self.drag.is_some_and(|d| d.moved) {
            if k.sym == sym::ESCAPE {
                (self.drag, self.drop, self.armed) = (None, None, None);
                return Out::Redraw;
            }
            return Out::None;
        }
        let m = k.mods;
        if m.alt && !m.ctrl {
            let letter = char::from_u32(k.sym).map(|c| c.to_ascii_lowercase());
            return match (letter, k.sym) {
                (Some('o'), _) => Out::Close,
                (Some('n'), _) => Out::Act(Cmd::NewWindow.encode()),
                (_, d @ 0x31..=0x39) => self.cards.get((d - 0x31) as usize).map_or(Out::None, |c| Out::Run(Cmd::Go(c.id).encode())),
                _ => Out::None,
            };
        }
        let editing = !self.field.is_empty();
        match k.sym {
            sym::UP | sym::KP_UP => return self.go(Dir::Up),
            sym::DOWN | sym::KP_DOWN => return self.go(Dir::Down),
            sym::LEFT | sym::KP_LEFT if !editing && !m.ctrl && !m.shift => return self.go(Dir::Left),
            sym::RIGHT | sym::KP_RIGHT if !editing && !m.ctrl && !m.shift => return self.go(Dir::Right),
            sym::HOME | sym::KP_HOME if m.ctrl => return self.go(Dir::First),
            sym::END | sym::KP_END if m.ctrl => return self.go(Dir::Last),
            sym::TAB | sym::ISO_LEFT_TAB => {
                let back = m.shift || k.sym == sym::ISO_LEFT_TAB;
                let order = self.order();
                let at = self.sel_card().and_then(|ci| order.iter().position(|&o| o == ci));
                return self.go(match (back, at) {
                    (false, Some(a)) if a + 1 == order.len() => Dir::First,
                    (true, Some(0)) => Dir::Last,
                    (false, _) => Dir::Right,
                    (true, _) => Dir::Left,
                });
            }
            sym::PAGE_UP | sym::KP_PAGE_UP | sym::PAGE_DOWN | sym::KP_PAGE_DOWN => {
                let page = (self.view_h() - 40).max(40);
                let down = matches!(k.sym, sym::PAGE_DOWN | sym::KP_PAGE_DOWN);
                let was = self.scroll;
                self.scroll = (self.scroll + if down { page } else { -page }).clamp(0, self.max_scroll());
                return if was != self.scroll { Out::Redraw } else { Out::None };
            }
            sym::RETURN | sym::KP_ENTER => return self.chosen().map_or(Out::None, |id| Out::Run(Cmd::Go(id).encode())),
            _ => {}
        }
        match self.field.key(k) {
            Edit::Ignored | Edit::Same => Out::None,
            Edit::Moved => Out::Redraw,
            Edit::Changed => {
                self.lower = self.field.text().trim().to_lowercase();
                self.settle();
                Out::Redraw
            }
            Edit::Paste => Out::Paste,
            Edit::Copy(t) => Out::Copy(t),
            Edit::Cut(t) => {
                self.lower = self.field.text().trim().to_lowercase();
                self.settle();
                Out::Copy(t)
            }
        }
    }

    fn paste(&mut self, text: &str, _: &Cx) -> Out {
        if self.field.insert(&text.replace(['\n', '\r'], " ")) {
            self.lower = self.field.text().trim().to_lowercase();
            self.settle();
            Out::Redraw
        } else {
            Out::None
        }
    }

    fn pointer(&mut self, x: f32, y: f32, cx: &Cx) -> Out {
        if self.field.dragging() {
            let r = self.head(cx.text).search;
            return if self.field.drag_at(x, r, Look::Search, cx.text) { Out::Redraw } else { Out::None };
        }
        if let Some(d) = self.drag.as_mut() {
            d.moved |= (x - d.from.0).hypot(y - d.from.1) >= DRAG_PX;
            if d.moved {
                let (was, over) = (self.drop, self.over.take());
                self.drop = self.drop_at(x, y);
                return if was != self.drop || over.is_some() { Out::Redraw } else { Out::None };
            }
        }
        let over = self.hit_at(cx.text, x, y);
        if std::mem::replace(&mut self.over, over) != over { Out::Redraw } else { Out::None }
    }

    fn button(&mut self, c: Click, cx: &Cx) -> Out {
        let hit = self.hit_at(cx.text, c.x, c.y);
        if c.pressed {
            self.armed = hit;
            return match hit {
                Some(Hit::Field) => {
                    let r = self.head(cx.text).search;
                    let clicks = self.clicks.press(c.time);
                    self.field.press_at(c.x, r, Look::Search, cx.text, clicks, false);
                    Out::Redraw
                }
                Some(Hit::Card(id) | Hit::CardClose(id)) => {
                    self.sel = Some(id);
                    self.drag = matches!(hit, Some(Hit::Card(_))).then_some(Drag { id, from: (c.x, c.y), moved: false });
                    Out::Redraw
                }
                Some(_) => Out::Redraw,
                None => Out::None,
            };
        }
        self.field.release();
        let armed = self.armed.take();
        if let Some(d) = self.drag.take().filter(|d| d.moved) {
            let to = self.drop.take().or_else(|| self.drop_at(c.x, c.y));
            return match to {
                Some(Drop::Section(g)) => {
                    self.dropped = Some((d.id, g));
                    Out::Act(Cmd::Move.encode())
                }
                Some(Drop::Tile) => Out::Act(Cmd::NewGroup(Some(d.id)).encode()),
                None => Out::Redraw,
            };
        }
        self.drag = None;
        let Some(hit) = hit.filter(|&h| armed == Some(h)) else { return Out::Redraw };
        match hit {
            Hit::Card(id) => Out::Run(Cmd::Go(id).encode()),
            Hit::CardClose(id) => Out::Act(Cmd::Close(id).encode()),
            Hit::NewGroup | Hit::Tile => Out::Act(Cmd::NewGroup(None).encode()),
            Hit::NewWindow => Out::Act(Cmd::NewWindow.encode()),
            Hit::Close => Out::Close,
            Hit::Add(g) => Out::Act(Cmd::AddTo(g as u8).encode()),
            Hit::Chip(g) => Out::Act(Cmd::EditGroup(g as u8).encode()),
            Hit::Field => Out::Redraw,
        }
    }

    fn scroll(&mut self, dy: f32, _: f32, _: f32, _: &Cx) -> Out {
        let was = self.scroll;
        self.scroll = (self.scroll + dy.round() as i32).clamp(0, self.max_scroll());
        if was != self.scroll { Out::Redraw } else { Out::None }
    }

    fn contains(&self, x: f32, y: f32, _: &Cx) -> bool {
        inside(self.area, x, y)
    }

    fn cursor(&self, x: f32, y: f32, cx: &Cx) -> Cursor {
        match self.hit_at(cx.text, x, y) {
            Some(Hit::Field) => Cursor::Text,
            Some(_) => Cursor::Pointer,
            None => Cursor::Default,
        }
    }

    fn step(&mut self, now: Instant) -> bool {
        self.fade.step(now)
    }

    fn handles_escape(&self) -> bool {
        !self.field.is_empty() || self.drag.is_some_and(|d| d.moved)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }

    fn draw(&self, p: &mut Paint, cx: &Cx) {
        let t = cx.text;
        p.fade = self.fade.value();
        let (ax, ay, aw, ah) = self.area;
        if aw < 120 || ah < HEAD_H + 60 {
            return;
        }
        backdrop(p, self.area, cx.g);
        let h = self.head(t);
        let cy = ay + 14 + H_SEARCH / 2;
        t.draw(p, ax + PAD_X, cy, tr(Str::Windows), Ink::new(PX_TITLE, fg()).bold());
        if let Some(x) = h.count {
            let mut buf = self.scratch.borrow_mut();
            buf.clear();
            self.count_text(&mut buf);
            t.draw(p, x, cy + 1, &buf, Ink::new(PX_HINT, dim()));
        }
        field::paint(p, t, &self.field, h.search, Look::Search, true);
        let lit = |hit| self.over == Some(hit);
        if let (Some(g), Some(w)) = (h.group, h.window) {
            ghost(p, t, g, Icon::Group, h.labels.then(|| tr(Str::OvBtnNewGroup)), PX, lit(Hit::NewGroup), 8.0);
            ghost(p, t, w, Icon::Plus, h.labels.then(|| tr(Str::OvActNewWindow)), PX, lit(Hit::NewWindow), 8.0);
        }
        let c = h.close;
        if lit(Hit::Close) {
            p.rrect(c.0, c.1, c.2, c.3, 8.0, WHITE, 0.07);
        }
        icons::paint(p, Icon::Cross, (c.0 + c.2 / 2) as f32, (c.1 + c.3 / 2) as f32, 14.0, 1.5, if lit(Hit::Close) { fg() } else { dim() }, 1.0);
        fill(p, ax, ay + HEAD_H - 1, aw, 1, WHITE, 0.07);

        let (vy0, vy1) = (ay + HEAD_H, ay + ah);
        let off = vy0 - self.scroll;
        let mut q = clipped(p, vy0, vy1);
        let q = &mut q;
        let selected = self.sel_card().map(|i| self.cards[i].id);
        let content = self.layout(|it| match it {
            Item::Sec(s, (x, y, w, hh)) => {
                if y + off + hh < vy0 || y + off > vy1 {
                    return;
                }
                self.paint_section(q, t, s, (x, y + off, w, hh));
            }
            Item::Card(ci, r) => {
                if r.1 + off + r.3 < vy0 || r.1 + off > vy1 {
                    return;
                }
                let c = &self.cards[ci];
                let lift = self.lift(c.id);
                let gc = c.group.and_then(|g| self.groups.get(g as usize)).map(|g| g.color);
                let state = CardState { over: lift != 0, close_lit: self.over == Some(Hit::CardClose(c.id)), selected: selected == Some(c.id), closable: self.cards.len() > 1, hue: gc };
                let shown = q.fade;
                if self.dragged(c.id) {
                    q.fade = shown * DRAGGED;
                }
                paint_card(q, t, (r.0, r.1 + off + lift, r.2, r.3), c, c.current, &state, ci);
                q.fade = shown;
            }
            Item::Tile((x, y, w, hh)) => {
                if y + off + hh >= vy0 && y + off <= vy1 {
                    paint_tile(q, t, (x, y + off, w, hh), self.over == Some(Hit::Tile) || self.drop == Some(Drop::Tile));
                }
            }
            Item::Empty((x, y, w, hh)) => {
                if y + off + hh >= vy0 && y + off <= vy1 {
                    let msg = tr(Str::OvLooseEmpty);
                    dashed(q, (x, y + off, w, hh), 10, WHITE, 0.07);
                    t.draw(q, x + (w - t.width(msg, PX)) / 2, y + off + hh / 2, msg, Ink::new(PX, faint()));
                }
            }
            Item::Nothing(y) => {
                let mut buf = self.scratch.borrow_mut();
                buf.clear();
                let _ = write!(buf, "{}{}{}", tr(Str::OvNoneBefore), self.field.text().trim(), tr(Str::OvNoneAfter));
                let msg = t.fit(&buf, PX, aw - 2 * PAD_X);
                t.draw(q, ax + (aw - t.width(&msg, PX)) / 2, y + off + 9, &msg, Ink::new(PX, dim()));
            }
        });
        if let Some((ty, th)) = thumb(content, vy1 - vy0, self.scroll) {
            q.rrect(ax + aw - 8, vy0 + ty, 5, th, 2.5, WHITE, 0.16);
        }
    }

    fn draw_grid(&self, p: &mut Paint, grid: &mut dyn Grid, _: &Cx) {
        let (ax, ay, aw, ah) = self.area;
        if aw < 120 || ah < HEAD_H + 60 {
            return;
        }
        let (vy0, vy1) = (ay + HEAD_H, ay + ah);
        let off = vy0 - self.scroll;
        let fade = p.fade;
        let mut q = clipped(p, vy0, vy1);
        let mut rows = self.rows.borrow_mut();
        let (cw, lh) = grid.metrics(PREV_SCALE);
        let pitch = lh.max((10.5 * 1.55_f32).round() as i32);
        self.layout(|it| {
            let Item::Card(ci, r) = it else { return };
            let c = &self.cards[ci];
            let (x, y) = (r.0, r.1 + off + self.lift(c.id));
            if y + PREV_H < vy0 || y > vy1 {
                return;
            }
            let fade = if self.dragged(c.id) { fade * DRAGGED } else { fade };
            let (px, inner) = (x + 1 + PREV_PAD_X, r.2 - 2 - 2 * PREV_PAD_X);
            let (top, bottom) = (y + 1, y + 1 + PREV_H);
            let lines = ((PREV_H - PREV_PAD_Y) / pitch + 1).max(1) as usize;
            rows.clear();
            let running = grid.tail(c.id, lines, &mut rows);
            for (k, line) in rows.lines().rev().enumerate() {
                let cy = bottom - PREV_PAD_Y - pitch * k as i32 - pitch / 2;
                if cy - pitch / 2 < top || cy - lh / 2 < vy0 || cy - lh / 2 + lh > vy1 {
                    continue;
                }
                if line.is_empty() {
                    continue;
                }
                let mask = (((cy - top) as f32) / (PREV_FADE * PREV_H as f32)).clamp(0.0, 1.0) * fade;
                let base = if k == 0 { if running { accent() } else { fg() } } else { PREV_INK };
                let ink = [0, 1, 2].map(|i| CARD_BG[i] + (base[i] - CARD_BG[i]) * mask);
                let text = overlay::fit(line, inner, |s| s.chars().count() as i32 * cw);
                grid.text(&mut q, px, cy, &text, PREV_SCALE, ink);
            }
        });
        let _ = ax;
    }
}

impl Overview {
    pub(super) fn go(&mut self, d: Dir) -> Out {
        let order = self.order();
        if order.is_empty() {
            return Out::None;
        }
        let at = self.sel_card().and_then(|ci| order.iter().position(|&o| o == ci));
        let to = match at {
            None => if matches!(d, Dir::Up | Dir::Left | Dir::Last) { order.len() - 1 } else { 0 },
            Some(a) => step(&self.counts(), self.grid().0 as usize, a, d),
        };
        let ci = order[to];
        self.sel = Some(self.cards[ci].id);
        self.reveal(ci);
        Out::Redraw
    }

    pub(super) fn chosen(&self) -> Option<u32> {
        self.sel_card().or_else(|| self.order().first().copied()).map(|ci| self.cards[ci].id)
    }
}
