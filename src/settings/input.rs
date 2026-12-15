use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ChipDrag {
    pub(super) chip: Chip,
    pub(super) from: (i32, i32),
    pub(super) at: (i32, i32),
    pub(super) moved: bool,
}

pub(super) const DRAG_SLOP: i32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Edit {
    pub(super) row: Row,
    pub(super) text: String,
    pub(super) selected: bool,
}

pub(super) const EDIT_MAX: usize = 7;

impl Edit {
    pub(super) fn push(&mut self, c: char) {
        let c = if c == ',' { '.' } else { c };
        if !(c.is_ascii_digit() || c == '.' || c == '-') {
            return;
        }
        if std::mem::take(&mut self.selected) {
            self.text.clear();
        }
        let ok = match c {
            '.' => !self.text.contains('.'),
            '-' => self.text.is_empty(),
            _ => true,
        };
        if ok && self.text.len() < EDIT_MAX {
            self.text.push(c);
        }
    }
}

impl Settings {
    pub fn pointer(&mut self, x: f32, y: f32) -> Effect {
        let bx = self.rect.0;
        if let Some(row) = self.drag {
            let t = self.along(x - bx as f32);
            let (lo, hi, _) = row.range();
            let before = self.draft.clone();
            self.draft.set(row, lo + t * (hi - lo));
            self.set_hover(Hit::Slider(row, t));
            return if self.draft != before { Effect::Apply } else { Effect::None };
        }
        if let Some(d) = self.chip_drag {
            let at = self.content_at(x, y);
            let moved = d.moved || (at.0 - d.from.0).abs().max((at.1 - d.from.1).abs()) > DRAG_SLOP;
            self.chip_drag = Some(ChipDrag { at, moved, ..d });
            if !moved {
                return Effect::None;
            }
            self.set_hover(Hit::Chip(d.chip));
            let before = self.draft.input.chips.clone();
            self.place_chip(d.chip, self.slot_near(at));
            self.chip_sel = self.slots().iter().position(|&c| c == d.chip).unwrap_or(0);
            return if self.draft.input.chips != before { Effect::Apply } else { Effect::Redraw };
        }
        let now = self.hit(x, y);
        let same = |a: Hit, b: Hit| match (a, b) {
            (Hit::Slider(r, _), Hit::Slider(s, _)) => r == s,
            _ => a == b,
        };
        let changed = !same(now, self.hover);
        self.set_hover(now);
        if changed { Effect::Redraw } else { Effect::None }
    }

    pub fn press(&mut self, x: f32, y: f32) -> Effect {
        self.focus = true;
        let hit = self.hit(x, y);
        self.set_hover(hit);
        if hit.row().is_some() {
            self.tabs_focus = false;
        }
        let committed = self.commit_edit();
        let again = matches!((hit, committed), (Hit::Value(r), Some((c, _))) if r == c);
        let e = self.press_on(hit, again);
        if let Hit::Chip(chip) = hit {
            let at = self.content_at(x, y);
            self.chip_drag = Some(ChipDrag { chip, from: at, at, moved: false });
        }
        if e == Effect::None && committed.is_some_and(|(_, changed)| changed) { Effect::Apply } else { e }
    }

    pub(super) fn press_on(&mut self, hit: Hit, skip_edit: bool) -> Effect {
        match hit {
            Hit::Value(row) => {
                self.sel = row.index();
                if !skip_edit {
                    self.start_edit(row, None);
                }
                Effect::Redraw
            }
            Hit::Slider(row, t) => {
                self.sel = row.index();
                self.drag = Some(row);
                let (lo, hi, _) = row.range();
                let before = self.draft.clone();
                self.draft.set(row, lo + t * (hi - lo));
                if self.draft != before { Effect::Apply } else { Effect::Redraw }
            }
            Hit::Arrow(dir) => {
                self.sel = 0;
                self.pick(dir);
                Effect::Apply
            }
            Hit::Toggle(row) => {
                self.sel = row.index();
                self.flip(row);
                Effect::Apply
            }
            Hit::Defaults => {
                self.defaults();
                Effect::Apply
            }
            Hit::Tab(page) => {
                self.set_page(page);
                self.tabs_focus = true;
                Effect::Redraw
            }
            Hit::Choice(row, n) => {
                self.sel = row.index();
                self.choose(row, n);
                Effect::Apply
            }
            Hit::Chip(c) => {
                self.sel = Row::Chips.index();
                self.chip_sel = self.slots().iter().position(|&x| x == c).unwrap_or(0);
                Effect::Redraw
            }
            Hit::Row(row) => {
                self.sel = row.index();
                Effect::Redraw
            }
            Hit::Close => Effect::Close,
            Hit::Panel | Hit::Outside => Effect::None,
        }
    }

    pub(super) fn set_page(&mut self, page: Page) {
        self.commit_edit();
        if page != self.page {
            let r = self.tab_rect(self.page);
            let (x, w) = (mix(self.ind_from.0, r.0 as f32, ease(self.ind_t)), mix(self.ind_from.1, r.2 as f32, ease(self.ind_t)));
            self.ind_from = (x, w);
            self.ind_t = 0.0;
            self.clock = None;
            self.page = page;
            self.sel = 0;
            self.scroll = 0;
            self.chip_drag = None;
        }
    }

    pub(super) fn choose(&mut self, row: Row, n: usize) {
        match row {
            Row::Mode => self.draft.input.inline = n == 1,
            Row::Clock => self.draft.input.clock24 = n == 1,
            Row::Cursor => self.draft.input.cursor = CursorKind::ALL[n.min(2)],
            Row::Language => self.draft.lang = i18n::Setting::ALL[n.min(2)],
            Row::Tabs => {
                self.draft.windows.tabs = TabsPos::ALL[n.min(2)];
                if self.draft.windows.tabs != TabsPos::Top {
                    self.draft.windows.side = true;
                }
            }
            _ => {}
        }
    }

    pub(super) fn chosen(&self, row: Row) -> usize {
        match row {
            Row::Mode => self.draft.input.inline as usize,
            Row::Cursor => CursorKind::ALL.iter().position(|&c| c == self.draft.input.cursor).unwrap_or(0),
            Row::Language => i18n::Setting::ALL.iter().position(|&l| l == self.draft.lang).unwrap_or(0),
            Row::Tabs => TabsPos::ALL.iter().position(|&t| t == self.draft.windows.tabs).unwrap_or(0),
            _ => self.draft.input.clock24 as usize,
        }
    }

    pub(super) fn slots(&self) -> [Chip; Chip::COUNT] {
        let on = &self.draft.input.chips;
        let mut out = [Chip::Time; Chip::COUNT];
        let off = Chip::ALL.into_iter().filter(|c| !on.contains(c));
        for (slot, c) in out.iter_mut().zip(on.iter().copied().chain(off)) {
            *slot = c;
        }
        out
    }

    pub(super) fn toggle_chip(&mut self, c: Chip) {
        let chips = &mut self.draft.input.chips;
        match chips.iter().position(|&x| x == c) {
            Some(i) => {
                chips.remove(i);
            }
            None => chips.push(c),
        }
    }

    pub(super) fn place_chip(&mut self, c: Chip, to: usize) {
        let chips = &mut self.draft.input.chips;
        let at = chips.iter().position(|&x| x == c);
        if to < chips.len() || (to == chips.len() && at.is_none() && !chips.is_empty()) {
            if let Some(i) = at {
                chips.remove(i);
            }
            chips.insert(to.min(chips.len()), c);
        } else if let Some(i) = at {
            if to >= chips.len() {
                chips.remove(i);
            }
        } else if chips.is_empty() && to == 0 {
            chips.push(c);
        }
    }

    pub(super) fn slot_near(&self, (x, y): (i32, i32)) -> usize {
        let (x0, y0, w, h) = self.slot_rect(0);
        let lines = (Chip::COUNT as i32 + CHIP_COLS - 1) / CHIP_COLS;
        let col = ((x - x0).div_euclid(w + CHIP_GAP)).clamp(0, CHIP_COLS - 1);
        let line = ((y - y0).div_euclid(h + CHIP_GAP)).clamp(0, lines - 1);
        ((line * CHIP_COLS + col) as usize).min(Chip::COUNT - 1)
    }

    pub(super) fn nudge(&mut self, dir: i32) -> Effect {
        let on = self.draft.input.chips.len();
        let from = self.chip_sel;
        let to = from as i32 + dir;
        if from >= on || to < 0 || to as usize >= on {
            return Effect::None;
        }
        self.draft.input.chips.swap(from, to as usize);
        self.chip_sel = to as usize;
        Effect::Apply
    }

    #[cfg(test)]
    pub fn hold(&mut self, chip: Chip, at: (i32, i32)) {
        self.chip_drag = Some(ChipDrag { chip, from: at, at, moved: true });
        self.hover = Hit::Chip(chip);
    }

    pub fn release(&mut self) -> Effect {
        let dragged = self.drag.take().is_some();
        match self.chip_drag.take() {
            Some(d) if !d.moved => {
                self.toggle_chip(d.chip);
                self.chip_sel = self.slots().iter().position(|&c| c == d.chip).unwrap_or(0);
                Effect::Apply
            }
            Some(_) => Effect::Settled,
            None if dragged => Effect::Settled,
            None => Effect::None,
        }
    }

    pub fn scroll_by(&mut self, px: i32) -> Effect {
        let to = (self.scroll + px).clamp(0, self.max_scroll());
        if to == self.scroll {
            return Effect::None;
        }
        self.scroll = to;
        Effect::Redraw
    }

    pub(super) fn reveal(&mut self, top: i32, h: i32) {
        let view = self.viewport_h() - BODY_TOP - BODY_BOTTOM;
        if top < self.scroll {
            self.scroll = top;
        } else if top + h > self.scroll + view {
            self.scroll = top + h - view;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll());
    }

    pub(super) fn reveal_sel(&mut self) {
        if self.tabs_focus {
            self.scroll = 0;
            return;
        }
        let lay = self.lay(self.page);
        let i = self.sel.min(lay.n - 1);
        let (top, h) = (lay.top[i], lay.h[i]);
        self.reveal(top, h);
        if i == 0 {
            self.scroll = 0;
        } else if i == lay.n - 1 && self.page.note().is_none() {
            self.scroll = self.scroll.max(self.max_scroll());
        }
    }

    pub fn key(&mut self, k: &Key) -> Effect {
        if self.edit.is_some() {
            return self.edit_key(k);
        }
        let row = self.row();
        if self.tabs_focus && !k.mods.ctrl && !k.mods.alt {
            match k.sym {
                sym::LEFT | sym::RIGHT => {
                    let n = (self.page.index() as i32 + if k.sym == sym::RIGHT { 1 } else { -1 }).rem_euclid(Page::ALL.len() as i32);
                    self.set_page(Page::ALL[n as usize]);
                    return Effect::Redraw;
                }
                sym::DOWN | sym::TAB if !k.mods.shift => return self.move_sel(1),
                sym::UP | sym::ISO_LEFT_TAB | sym::TAB => return self.move_sel(-1),
                sym::ESCAPE => return Effect::Close,
                sym::PAGE_UP | sym::PAGE_DOWN => {}
                _ => return Effect::None,
            }
        }
        if row.is_number() && !self.inert(row) && !k.mods.ctrl && !k.mods.alt
            && k.text.chars().next().is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        {
            self.start_edit(row, Some(&k.text));
            return Effect::Redraw;
        }
        let big = if k.mods.shift { 5.0 } else { 1.0 };
        match k.sym {
            sym::ESCAPE => Effect::Close,
            sym::PAGE_DOWN | sym::PAGE_UP => {
                let n = (self.page.index() as i32 + if k.sym == sym::PAGE_DOWN { 1 } else { -1 }).rem_euclid(Page::ALL.len() as i32);
                self.set_page(Page::ALL[n as usize]);
                Effect::Redraw
            }
            sym::TAB if k.mods.ctrl => {
                self.set_page(Page::ALL[(self.page.index() + 1) % Page::ALL.len()]);
                Effect::Redraw
            }
            sym::TAB if k.mods.shift => self.move_sel(-1),
            sym::ISO_LEFT_TAB | sym::UP => self.move_sel(-1),
            sym::TAB | sym::DOWN => self.move_sel(1),
            sym::LEFT if k.mods.alt && row == Row::Chips => self.nudge(-1),
            sym::RIGHT if k.mods.alt && row == Row::Chips => self.nudge(1),
            sym::LEFT => self.adjust(-big),
            sym::RIGHT => self.adjust(big),
            sym::SPACE | sym::RETURN | sym::KP_ENTER if matches!(row.kind(), Kind::Switch | Kind::Radios | Kind::Chips) => self.space(),
            _ => Effect::None,
        }
    }

    pub(super) fn set_hover(&mut self, now: Hit) {
        let same = match (now, self.hover) {
            (Hit::Slider(a, _), Hit::Slider(b, _)) => a == b,
            (a, b) => a == b,
        };
        if !same {
            self.prev = self.hover;
            self.mix = 0.0;
            self.clock = None;
        }
        self.hover = now;
    }

    pub(super) fn start_edit(&mut self, row: Row, typed: Option<&str>) {
        let mut e = Edit { row, text: String::new(), selected: typed.is_none() };
        match typed {
            Some(t) => t.chars().for_each(|c| e.push(c)),
            None => e.text = format!("{}", self.draft.get(row)),
        }
        self.edit = Some(e);
    }

    pub(super) fn commit_edit(&mut self) -> Option<(Row, bool)> {
        let e = self.edit.take()?;
        let before = self.draft.get(e.row);
        if let Ok(v) = e.text.replace(',', ".").parse::<f32>()
            && v.is_finite()
        {
            self.draft.set_exact(e.row, v);
        }
        Some((e.row, self.draft.get(e.row) != before))
    }

    pub(super) fn edit_key(&mut self, k: &Key) -> Effect {
        match k.sym {
            sym::ESCAPE => {
                self.edit = None;
                Effect::Redraw
            }
            sym::RETURN | sym::KP_ENTER => self.finish_edit(0),
            sym::TAB if k.mods.shift => self.finish_edit(-1),
            sym::ISO_LEFT_TAB => self.finish_edit(-1),
            sym::TAB | sym::DOWN => self.finish_edit(1),
            sym::UP => self.finish_edit(-1),
            sym::BACKSPACE => {
                if let Some(e) = self.edit.as_mut() {
                    if std::mem::take(&mut e.selected) {
                        e.text.clear();
                    } else {
                        e.text.pop();
                    }
                }
                Effect::Redraw
            }
            _ => {
                if let Some(e) = self.edit.as_mut().filter(|_| !k.mods.ctrl && !k.mods.alt) {
                    k.text.chars().for_each(|c| e.push(c));
                }
                Effect::Redraw
            }
        }
    }

    pub(super) fn finish_edit(&mut self, d: i32) -> Effect {
        let changed = self.commit_edit().is_some_and(|(_, c)| c);
        if d != 0 {
            self.move_sel(d);
        }
        if changed { Effect::Apply } else { Effect::Redraw }
    }

    pub(super) fn move_sel(&mut self, d: i32) -> Effect {
        let n = rows(self.page).len() as i32 + 1;
        let mut i = if self.tabs_focus { 0 } else { self.sel as i32 + 1 };
        for _ in 0..n {
            i = (i + d).rem_euclid(n);
            if i == 0 || !self.inert(rows(self.page)[i as usize - 1]) {
                break;
            }
        }
        self.tabs_focus = i == 0;
        if i > 0 {
            self.sel = i as usize - 1;
        }
        self.reveal_sel();
        Effect::Redraw
    }

    pub(super) fn row(&self) -> Row {
        rows(self.page)[self.sel.min(rows(self.page).len() - 1)]
    }

    pub(super) fn flip(&mut self, row: Row) {
        match row {
            Row::Bold => self.draft.font.bold = !self.draft.font.bold,
            Row::Blur => self.draft.blur = !self.draft.blur,
            Row::Autosuggest => self.draft.input.autosuggest = !self.draft.input.autosuggest,
            Row::Side => self.draft.windows.side = !self.draft.windows.side,
            _ => {}
        }
    }

    pub(super) fn space(&mut self) -> Effect {
        let row = self.row();
        match row.kind() {
            Kind::Chips => {
                let c = self.slots()[self.chip_sel];
                self.toggle_chip(c);
                self.chip_sel = self.slots().iter().position(|&x| x == c).unwrap_or(0);
            }
            Kind::Switch => self.flip(row),
            _ => self.choose(row, (self.chosen(row) + 1) % options(row).1),
        }
        Effect::Apply
    }

    pub(super) fn adjust(&mut self, n: f32) -> Effect {
        let row = self.row();
        match row.kind() {
            Kind::Picker => self.pick(n.signum() as i32),
            Kind::Switch => self.flip(row),
            Kind::Radios => {
                let count = options(row).1 as i32;
                let to = (self.chosen(row) as i32 + n.signum() as i32).rem_euclid(count);
                self.choose(row, to as usize)
            }
            Kind::Chips => {
                self.chip_sel = (self.chip_sel as i32 + n.signum() as i32).rem_euclid(Chip::COUNT as i32) as usize;
                return Effect::Redraw;
            }
            Kind::Slider => {
                let (_, _, step) = row.range();
                let v = self.draft.get(row) + n * step;
                self.draft.set(row, v);
            }
        }
        Effect::Apply
    }
}
