use super::*;

pub(super) fn give_back_to_overlays<'a>(overlays: &Stack, extent: &mut overlay::Extent, soft: &mut Soft, panes: impl Iterator<Item = &'a mut Pane>, geo: Geo) {
    let now = overlays.extent(geo);
    let was = std::mem::replace(extent, now);
    let part = match was.to_restore(now) {
        None => return,
        Some(overlay::Extent::Part(b)) => b,
        Some(_) => return soft.invalidate(),
    };
    let r = panes::Rect::new(part.0, part.1, part.2, part.3);
    if !soft.restore(r) {
        return soft.invalidate();
    }
    for (pi, pane) in panes.enumerate() {
        for row in soft.rows_under(pi, r.y, r.y2()) {
            pane.view.invalidate_row(row);
        }
    }
}

impl App {
    pub(super) fn draw(&mut self) {
        if !self.dirty {
            self.waiting = None;
            return;
        }
        if self.plat.frame_pending() {
            self.waiting.get_or_insert_with(Instant::now);
            return;
        }
        let (ml, mt, mb) = geom::margins(self.ui.maximized);
        let (w, h) = (self.w as usize + 2 * ml, self.h as usize + mt + mb);
        let geo = self.geo();
        let chips_on = self.chips_on();
        let (drag, spinning) = (self.dnd_view(), self.spinning());
        let sh = self.shown();
        let (n, focus) = (sh.n, sh.focus);
        let ws = self.soft.workspace(self.w, self.h);
        self.slots.clear();
        self.slots.extend((0..n).map(|i| Slot { rect: sh.rect(i, ws), focus: i == focus, framed: n > 1 }));
        self.soft.set_layout(&self.slots);
        let handle = self.edge_drag.map(|d| (d.edge, true)).or(self.edge_hover.map(|e| (e, false)));
        self.soft.set_handle(handle.and_then(|(e, drags)| Some((panes::edge_line(sh.kind, n, ws, &sh.tracks, e)?, drags))));
        let cross = if n > 1 { self.pane_hover.filter(|&i| i < n) } else { None };
        for i in [self.close_shown, cross].into_iter().flatten().filter(|&i| i < n) {
            for r in self.soft.close_rows(i) {
                let (wi, pj) = sh.locate(i);
                self.wins[wi].panes[pj].view.invalidate_row(r);
            }
        }
        if self.overlays.has(overview::TAG) {
            self.sync_overview();
        }
        let Some(fb) = self.plat.framebuffer(w, h) else {
            self.waiting.get_or_insert_with(Instant::now);
            return;
        };
        self.waiting = None;
        let win = &self.wins[self.cur];
        let branch = if chips_on { win.pane().ctx.get(Chip::Branch) } else { "" };
        let shell = crate::os::shell::path();
        let shell = shell.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()).unwrap_or("shell");
        let shell = shell.strip_suffix(".exe").unwrap_or(shell);
        let (cols, rows) = win.pane().size;
        self.soft.set_status(shell, branch, cols, rows);
        self.soft.set_ui(self.ui);
        let run = sh.run();
        give_back_to_overlays(&self.overlays, &mut self.overlay_extent, &mut self.soft, self.wins[run.clone()].iter_mut().flat_map(|w| w.panes.iter_mut()), geo);
        let chips = &self.cfg.input.chips;
        for (i, pane) in self.wins[run].iter_mut().flat_map(|w| w.panes.iter_mut()).enumerate() {
            pane.proxy.pending.store(false, Ordering::Release);
            self.soft.select(i);
            self.soft.set_dim(if i == focus { 255 } else { UNFOCUSED });
            let mut t = pane.term.lock();
            let hover = self.grid_hover.filter(|&(p, _)| p == i).map(|(_, r)| r);
            pane.chips.frame(bar::Frame { on: chips_on, changed: pane.ctx_dirty, focused: self.ui.focused && i == focus, hover }, &pane.history, &mut t, &mut pane.view, &mut Target { soft: &mut self.soft, fb, w, h });
            drop(t);
            pane.chips.paint(&pane.history, chips, &pane.view, &mut self.soft, fb, (w, h));
            pane.ctx_dirty = false;
        }
        self.soft.set_dim(255);
        self.soft.select(0);
        if let Some(i) = self.close_shown.filter(|&i| i < n && Some(i) != cross) {
            self.soft.clear_pane_close(fb, i);
        }
        if let Some(i) = cross {
            self.soft.paint_pane_close(fb, i, self.close_hot);
        }
        self.close_shown = cross;
        let top = self.cfg.windows.tabs == config::TabsPos::Top;
        let full = self.soft.last_full || self.side_dirty || (self.soft.title_painted && top) || drag.is_some();
        if full || self.spin_due {
            let look = window_list::Look { hover: self.side_hover, drag, phase: window_list::spin_phase(self.spin_t0.elapsed().as_millis()) };
            let edit: Editing = self.rename.as_ref().and_then(|r| self.wins.iter().position(|w| w.id == r.win).map(|wi| (wi, &r.field)));
            fill_items(&mut self.items, &self.wins, self.cur, top, edit);
            let scene = window_list::Scene { entries: &self.entries, groups: &self.gitems, items: &self.items, look };
            if !full {
                if top {
                    spin_tabs(&self.soft, fb, scene, (self.w, self.strip_first));
                } else {
                    spin_side(&self.soft, fb, scene);
                }
            } else if top {
                paint_tabs(&self.soft, fb, scene, (self.w, self.strip_first), edit, &mut self.side_scratch);
            } else {
                let right = self.cfg.windows.tabs == config::TabsPos::Right;
                paint_side(&self.soft, fb, scene, right, edit, &mut self.side_scratch);
            }
            self.side_dirty = false;
            self.spin_due = false;
            self.spin_at = spinning.then(|| Instant::now() + Duration::from_millis(window_list::SPIN_EVERY_MS));
        }
        let mut animating = false;
        if let (Some(p), Some(rect)) = (self.panel.as_mut(), self.soft.prefs_rect()) {
            let was = p.animating();
            animating = p.step(Instant::now());
            if self.soft.last_full || self.prefs_dirty || was || animating {
                self.soft.clear_rect(fb, rect);
                p.draw(fb, w, h, (ml, mt));
            }
        }
        if let (Some(p), Some(b), Some(rect)) = (self.hosts.as_mut(), self.book.as_ref(), self.soft.prefs_rect()) {
            let was = p.animating();
            animating |= p.step(Instant::now());
            if self.soft.last_full || self.prefs_dirty || was || animating {
                self.soft.clear_rect(fb, rect);
                p.draw(fb, w, h, (ml, mt), &b.hosts);
            }
        }
        self.prefs_dirty = false;
        let mut grid = AppGrid { soft: &self.soft, wins: &self.wins, scratch: &mut self.side_scratch };
        animating |= self.overlays.draw_with(fb, (w, h), (ml, mt), geo, Instant::now(), &mut grid);
        self.plat.present();
        self.dirty = animating;
    }
}
