use super::*;

impl App {
    pub(super) const SAVE_DELAY: Duration = Duration::from_millis(300);

    pub(super) fn make_settings(&self) -> Settings {
        Settings::open(&self.shown_font, self.opacity)
            .with_input(&self.cfg.input)
            .with_windows(&self.cfg.windows)
            .with_blur(self.cfg.blur, self.plat.blur_supported())
            .with_lang(self.cfg.lang)
    }

    pub(super) fn toggle_settings(&mut self) {
        if self.panel.is_some() {
            self.close_settings();
            return;
        }
        if self.hosts.is_some() {
            self.close_hosts();
        }
        let mut s = self.make_settings();
        s.start_faded();
        self.panel = Some(Box::new(s));
        self.ui.prefs = true;
        self.repeat = None;
        self.relayout();
    }

    pub(super) fn open_settings(&mut self) {
        match self.panel.as_mut() {
            None => self.toggle_settings(),
            Some(p) => {
                p.focus = true;
                self.prefs_dirty = true;
                self.dirty = true;
            }
        }
    }

    pub(super) fn close_settings(&mut self) {
        self.flush_save();
        if self.panel.take().is_none() {
            return;
        }
        self.ui.prefs = false;
        if self.hover == Hit::Prefs {
            self.hover = Hit::Client;
        }
        self.relayout();
    }

    pub(super) fn apply(&mut self, d: &settings::Draft) {
        self.opacity = d.opacity;
        if self.cfg.lang != d.lang {
            self.cfg.lang = d.lang;
            i18n::set(d.lang.resolve_here());
        }
        if self.cfg.blur != d.blur {
            self.cfg.blur = d.blur;
            self.set_blur();
        }
        if self.cfg.windows != d.windows {
            self.cfg.windows = d.windows.clone();
            self.relist();
        }
        if d.font != self.shown_font {
            self.base_px = d.font.size;
            self.soft.update_fonts(&d.font);
            self.shown_font = d.font.clone();
            (self.cw, self.ch) = self.soft.cell();
        }
        self.soft.set_opacity(d.opacity);
        self.set_input(&d.input);
        self.relayout();
    }

    pub(super) fn set_input(&mut self, input: &config::InputCfg) {
        if *input == self.cfg.input {
            return;
        }
        let clock_changed = input.clock24 != self.cfg.input.clock24;
        if input.cursor != self.cfg.input.cursor {
            for p in self.wins.iter().flat_map(|w| &w.panes) {
                session::set_cursor(&p.term, input.cursor);
            }
        }
        self.cfg.input = input.clone();
        let on = self.chips_on();
        for p in self.shown_panes_mut() {
            p.refresh.clock_at = None;
            if on {
                p.refresh.due = Some(Instant::now());
                if clock_changed {
                    p.ctx = Context::default();
                    p.history.set_ctx(&p.ctx);
                }
            }
            p.ctx_dirty = true;
        }
        self.sync_flag();
    }

    pub(super) fn panel_effect(&mut self, e: Effect) {
        if e == Effect::None {
            return;
        }
        self.prefs_dirty = true;
        self.dirty = true;
        match e {
            Effect::None | Effect::Redraw => {}
            Effect::Apply => {
                let Some(d) = self.panel.as_ref().map(|p| p.draft.clone()) else { return };
                self.apply(&d);
                let settled = self.panel.as_ref().is_some_and(|p| p.settled());
                self.save_at = settled.then(|| Instant::now() + Self::SAVE_DELAY);
            }
            Effect::Settled => self.save_at = Some(Instant::now()),
            Effect::Close => {
                self.repeat = None;
                self.close_settings();
            }
        }
    }

    pub(super) fn tick_save(&mut self) {
        if self.save_at.is_none_or(|t| Instant::now() < t) {
            return;
        }
        if self.panel.as_ref().is_some_and(|p| !p.settled()) {
            self.save_at = None;
            return;
        }
        self.flush_save();
    }

    pub(super) fn flush_save(&mut self) {
        self.save_at = None;
        let Some(p) = self.panel.as_mut() else { return };
        let d = p.commit().clone();
        let changes = p.changes();
        if changes.is_empty() {
            return;
        }
        self.apply(&d);
        let Some(p) = self.panel.as_mut() else { return };
        match config::save(&changes) {
            Ok(_) => {
                p.saved();
                self.cfg.font = d.font.clone();
                self.cfg.opacity = Some(d.opacity);
                self.cfg_px = d.font.size;
            }
            Err(e) => {
                p.notice = Some(format!("{}{e}", tr(Str::NotSaved)));
                self.prefs_dirty = true;
                self.dirty = true;
            }
        }
    }

    pub(super) fn prefs_box(&self) -> Option<(i32, i32, i32, i32)> {
        if self.panel.is_none() && self.hosts.is_none() {
            return None;
        }
        self.soft.prefs_box((self.w, self.h))
    }

    pub(super) fn in_prefs(&self, x: f32, y: f32) -> bool {
        self.prefs_box().is_some_and(|(bx, by, bw, bh)| x >= bx as f32 && x < (bx + bw) as f32 && y >= by as f32 && y < (by + bh) as f32)
    }

    pub(super) fn prefs_cursor(&self) -> u32 {
        match self.panel.as_ref().map(|p| p.hover) {
            Some(settings::Hit::Value(_)) => cursor::TEXT,
            Some(settings::Hit::Panel | settings::Hit::Outside | settings::Hit::Row(_)) | None => cursor::DEFAULT,
            Some(_) => cursor::POINTER,
        }
    }

    pub(super) fn panel_button(&mut self, pressed: bool) -> bool {
        let over = self.in_prefs(self.mouse.0, self.mouse.1);
        let Some(p) = self.panel.as_mut() else { return false };
        if !pressed {
            let e = p.release();
            self.panel_effect(e);
            return false;
        }
        if !over {
            if p.focus {
                p.focus = false;
                self.prefs_dirty = true;
                self.dirty = true;
            }
            return false;
        }
        let e = p.press(self.mouse.0, self.mouse.1);
        self.prefs_dirty = true;
        self.panel_effect(e);
        true
    }

    pub(super) fn reload(&mut self) -> bool {
        let cfg = config::load();
        i18n::set(cfg.lang.resolve_here());
        for p in self.wins.iter().flat_map(|w| &w.panes) {
            session::set_cursor(&p.term, cfg.input.cursor);
        }
        self.cfg = cfg.clone();
        self.relist();
        self.ui.status = cfg.status_bar;
        self.soft.set_ui(self.ui);
        self.set_blur();
        self.opacity = cfg.opacity.unwrap_or(chrome::OPACITY);
        self.base_px = cfg.font.size;
        self.cfg_px = cfg.font.size;
        self.soft.set_fonts(&cfg.font);
        self.shown_font = cfg.font.clone();
        self.soft.set_opacity(cfg.opacity.unwrap_or(chrome::OPACITY));
        (self.cw, self.ch) = self.soft.cell();
        for p in self.wins.iter_mut().flat_map(|w| &mut w.panes) {
            p.refresh.clock_at = None;
        }
        if self.chips_on() {
            for p in self.shown_panes_mut() {
                p.refresh.due = Some(Instant::now());
            }
        }
        self.sync_flag();
        if self.panel.is_some() {
            let mut s = self.make_settings();
            if let Some(old) = self.panel.as_ref() {
                (s.page, s.focus) = (old.page, old.focus);
            }
            self.panel = Some(Box::new(s));
            self.save_at = None;
        }
        self.relayout();
        true
    }

    pub(super) fn zoom(&mut self, px: f32) -> bool {
        self.base_px = px.clamp(8.0, 48.0);
        self.shown_font.size = self.base_px;
        self.soft.set_font_px(self.base_px);
        (self.cw, self.ch) = self.soft.cell();
        self.relayout();
        true
    }
}
