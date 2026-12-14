use super::*;

impl Hosts {
    pub fn key(&mut self, k: &Key, hosts: &[Host]) -> Effect {
        let m = k.mods;
        if k.sym == sym::ESCAPE {
            if self.view != View::List {
                self.list(hosts);
                return Effect::Redraw;
            }
            if !self.query.is_empty() {
                self.query.set("");
                self.sel = 0;
                self.scroll = 0;
                self.sync(hosts, None);
                return Effect::Redraw;
            }
            return Effect::Close;
        }
        if k.sym == sym::TAB || k.sym == sym::ISO_LEFT_TAB {
            return self.tab(if m.shift || k.sym == sym::ISO_LEFT_TAB { -1 } else { 1 }, hosts);
        }
        let enter = matches!(k.sym, sym::RETURN | sym::KP_ENTER);
        if let Focus::Btn(b) = self.focus {
            if enter || k.sym == sym::SPACE {
                return self.press_btn(b, hosts);
            }
            if self.view == View::List && !k.text.is_empty() && !m.ctrl && !m.alt {
                self.focus = Focus::Search;
            } else {
                return Effect::None;
            }
        }
        match (self.view, self.focus) {
            (View::List, Focus::Search) => {
                let n = self.shown.len();
                match k.sym {
                    sym::UP | sym::DOWN if n > 0 => {
                        self.sel = if k.sym == sym::DOWN { (self.sel + 1) % n } else { (self.sel + n - 1) % n };
                        self.reveal_sel(hosts);
                        return Effect::Redraw;
                    }
                    _ if enter => {
                        return match self.shown.get(self.sel) {
                            Some(&host) => Effect::Connect { host, window: m.ctrl },
                            None => Effect::None,
                        };
                    }
                    _ => {}
                }
                let e = self.query.key(k);
                if e == Edit::Changed {
                    self.sel = 0;
                    self.scroll = 0;
                    self.sync(hosts, None);
                }
                self.field_effect(e)
            }
            (View::Edit, Focus::Field(f)) => {
                if enter {
                    return self.save(hosts);
                }
                let e = self.form[f as usize].key(k);
                if e == Edit::Changed {
                    self.touched = true;
                    if f == Fld::Paste {
                        self.apply_paste(hosts);
                    }
                    self.scroll = self.scroll.clamp(0, self.max_scroll(hosts));
                }
                self.field_effect(e)
            }
            _ => Effect::None,
        }
    }

    pub fn paste(&mut self, text: &str, hosts: &[Host]) -> Effect {
        match (self.view, self.focus) {
            (View::List, Focus::Search) => {
                if self.query.insert(text) {
                    self.sel = 0;
                    self.scroll = 0;
                    self.sync(hosts, None);
                }
            }
            (View::Edit, Focus::Field(f)) => {
                if self.form[f as usize].insert(text) {
                    self.touched = true;
                    if f == Fld::Paste {
                        self.apply_paste(hosts);
                    }
                }
            }
            _ => return Effect::None,
        }
        Effect::Redraw
    }

    pub fn pointer(&mut self, x: f32, y: f32, hosts: &[Host]) -> Effect {
        let mut changed = false;
        if let Some((f, r)) = self.dragging(hosts) {
            let lx = x - self.rect.0 as f32;
            changed |= match f {
                None => self.query.drag_at(lx, r, Look::Find, &self.text),
                Some(f) => self.form[f as usize].drag_at(lx, r, Look::Box, &self.text),
            };
        }
        let now = self.hit(x, y, hosts);
        changed |= now != self.hover;
        self.hover = now;
        if changed { Effect::Redraw } else { Effect::None }
    }

    pub(super) fn dragging(&self, hosts: &[Host]) -> Option<(Option<Fld>, Rect)> {
        if self.query.dragging() {
            return Some((None, self.search_rect()));
        }
        FIELDS.into_iter().find(|&f| self.form[f as usize].dragging()).and_then(|f| Some((Some(f), self.field_rect(f, hosts)?)))
    }

    pub fn press(&mut self, x: f32, y: f32, clicks: u8, hosts: &[Host]) -> Effect {
        let hit = self.hit(x, y, hosts);
        self.hover = hit;
        self.focused = true;
        self.ring = false;
        let lx = x - self.rect.0 as f32;
        match hit {
            Hit::Outside => {
                self.focused = false;
                Effect::Redraw
            }
            Hit::Panel => Effect::Redraw,
            Hit::Close => Effect::Close,
            Hit::Back => {
                self.list(hosts);
                Effect::Redraw
            }
            Hit::Search => {
                self.focus = Focus::Search;
                self.query.press_at(lx, self.search_rect(), Look::Find, &self.text, clicks, false);
                Effect::Redraw
            }
            Hit::Row(i) => {
                self.sel = i;
                self.focus = Focus::Search;
                match self.shown.get(i) {
                    Some(&host) => Effect::Connect { host, window: false },
                    None => Effect::Redraw,
                }
            }
            Hit::Tool(i, t) => {
                self.sel = i;
                let Some(&host) = self.shown.get(i) else { return Effect::Redraw };
                match t {
                    Tool::Window => Effect::Connect { host, window: true },
                    Tool::Edit => {
                        self.edit(hosts, Some(host), None, false);
                        Effect::Redraw
                    }
                }
            }
            Hit::Field(f) => {
                self.focus = Focus::Field(f);
                if let Some(r) = self.field_rect(f, hosts) {
                    self.form[f as usize].press_at(lx, r, Look::Box, &self.text, clicks, false);
                }
                Effect::Redraw
            }
            Hit::Btn(b) => {
                if self.buttons(hosts).0.iter().any(|x| x.b == b && !x.off) {
                    self.focus = Focus::Btn(b);
                }
                self.press_btn(b, hosts)
            }
        }
    }

    pub fn release(&mut self) {
        self.query.release();
        for f in &mut self.form {
            f.release();
        }
    }

    pub fn scroll_by(&mut self, px: i32, hosts: &[Host]) -> Effect {
        let s = (self.scroll + px).clamp(0, self.max_scroll(hosts));
        if s == self.scroll {
            return Effect::None;
        }
        self.scroll = s;
        Effect::Redraw
    }

    pub fn over_text(&self) -> bool {
        matches!(self.hover, Hit::Search | Hit::Field(_))
    }

    pub fn over_button(&self) -> bool {
        matches!(self.hover, Hit::Close | Hit::Back | Hit::Row(_) | Hit::Tool(..) | Hit::Btn(_))
    }
}
