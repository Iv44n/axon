use super::*;

impl App {
    pub(super) fn new_win(&mut self) {
        self.close_overview();
        self.spawn_win(groups_ui::Spawn { activate: true, ..groups_ui::Spawn::default() });
    }

    pub(super) fn close_win(&mut self, i: usize) {
        if i >= self.wins.len() {
            return;
        }
        if self.wins.len() == 1 {
            self.quit = true;
            return;
        }
        let was = self.wins[self.cur].id;
        let of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let cur = groups::after_close_in(&of, self.cur, &[i]);
        self.wins.remove(i);
        self.cur = cur;
        self.prune_groups();
        self.rebuild_side();
        self.show_after_close(was);
    }

    pub(super) fn show_after_close(&mut self, was: u64) {
        if self.wins[self.cur].id != was {
            self.switch_to(self.cur);
        }
    }

    pub(super) fn split(&mut self, dir: panes::Dir) {
        let (n, kind, focus, mut tracks) = match self.wins[self.cur].group {
            Some(_) => {
                let sh = self.shown();
                (sh.n, sh.kind, sh.focus, sh.tracks)
            }
            None => (1, panes::Kind::Single, 0, panes::Tracks::EVEN),
        };
        let next = panes::after_split(kind, n, dir);
        let ws = self.soft.workspace(self.w, self.h);
        let (min_w, min_h) = self.soft.min_pane(panes::MIN_COLS, panes::MIN_ROWS);
        if n + 1 > panes::MAX_LEAVES {
            self.toast(tr(Str::ToastNoRoom));
            return;
        }
        let axis = match dir {
            panes::Dir::Cols => Some(panes::Axis::Cols),
            panes::Dir::Rows => Some(panes::Axis::Rows),
            panes::Dir::Auto if n <= 1 => Some(panes::Axis::Cols),
            panes::Dir::Auto if tracks.uneven() => {
                let r = panes::rect(kind, n, focus, ws, &tracks);
                Some(if r.w >= r.h { panes::Axis::Cols } else { panes::Axis::Rows })
            }
            panes::Dir::Auto => None,
        };
        let built = axis.is_some_and(|a| tracks.split(kind, n, focus, a));
        if built {
            tracks.normalize(next, n + 1);
        } else {
            tracks = panes::Tracks::EVEN;
        }
        if !panes::fits(next, n + 1, ws, &tracks, min_w, min_h) {
            if !panes::fits(next, n + 1, ws, &panes::Tracks::EVEN, min_w, min_h) {
                self.toast(tr(Str::ToastNoRoom));
                return;
            }
            tracks = panes::Tracks::EVEN;
        }
        let g = self.wins[self.cur].group.unwrap_or_else(|| self.group_around(self.cur));
        (self.groups[g].kind, self.groups[g].tracks) = (next, tracks);
        self.groups[g].collapsed = false;
        let o = groups_ui::Spawn { group: Some(g), after: Some(self.wins[self.cur].id), activate: true, ..groups_ui::Spawn::default() };
        self.spawn_win(o);
    }

    pub(super) fn set_focus(&mut self, pi: usize) {
        let sh = self.shown();
        if sh.grouped {
            if pi < sh.n && pi != sh.focus {
                self.switch_to(sh.first + pi);
            }
            return;
        }
        let (cur, reporting) = (self.cur, self.ui.focused);
        let w = &mut self.wins[cur];
        if pi >= w.panes.len() || pi == w.focus {
            return;
        }
        if reporting {
            report_focus(&w.panes[w.focus], false);
            report_focus(&w.panes[pi], true);
        }
        w.focus = pi;
        self.titled(cur);
    }

    pub(super) fn cycle_pane(&mut self, d: i32) {
        let sh = self.shown();
        if sh.n > 1 {
            self.set_focus(panes::cycle(sh.focus, sh.n, d));
        }
    }

    pub(super) fn close_pane_asked(&mut self, wi: usize, pi: usize) {
        match self.wins.get(wi) {
            Some(w) if w.panes.len() == 1 && pi == 0 => self.close_wins(&[w.id], None),
            _ => self.close_pane(wi, pi),
        }
    }

    pub(super) fn close_pane(&mut self, wi: usize, pi: usize) {
        let Some(w) = self.wins.get_mut(wi) else { return };
        if pi >= w.panes.len() {
            return;
        }
        if w.panes.len() == 1 {
            return self.close_win(wi);
        }
        let kept = (w.focus != pi).then(|| if w.focus > pi { w.focus - 1 } else { w.focus });
        w.panes.remove(pi);
        w.kind = panes::after_remove(w.kind, w.panes.len());
        w.focus = kept.unwrap_or_else(|| panes::focus_after_remove(pi));
        if self.ui.focused && wi == self.cur && kept.is_none() {
            report_focus(&w.panes[w.focus], true);
        }
        (self.pane_hover, self.grid_hover) = (None, None);
        if wi == self.cur {
            (self.selecting, self.held, self.cross_down) = (false, None, None);
        }
        self.relayout();
        self.rebuild_side();
        self.titled(wi);
    }

    pub(super) fn shown_for(&self, wi: usize) -> Shown {
        let w = &self.wins[wi];
        let Some(g) = w.group else {
            return Shown { first: wi, grouped: false, kind: w.kind, n: w.panes.len(), focus: w.focus, group: None, tracks: panes::Tracks::EVEN };
        };
        let (first, n) = groups::span(self.wins.iter().map(|w| w.group), g).unwrap_or((wi, 1));
        let (kind, tracks) = self.groups.get(g).map_or((panes::Kind::Single, panes::Tracks::EVEN), |g| (g.kind, g.tracks));
        Shown { first, grouped: true, kind: panes::fit_kind(kind, n), n, focus: wi.saturating_sub(first).min(n - 1), group: Some(g), tracks }
    }

    pub(super) fn shown(&self) -> Shown {
        self.shown_for(self.cur)
    }

    pub(super) fn pane(&self, i: usize) -> &Pane {
        let (wi, pj) = self.shown().locate(i);
        &self.wins[wi].panes[pj]
    }

    pub(super) fn pane_mut(&mut self, i: usize) -> &mut Pane {
        let (wi, pj) = self.shown().locate(i);
        &mut self.wins[wi].panes[pj]
    }

    pub(super) fn shown_panes(&self) -> impl Iterator<Item = &Pane> {
        self.wins[self.shown().run()].iter().flat_map(|w| w.panes.iter())
    }

    pub(super) fn shown_panes_mut(&mut self) -> impl Iterator<Item = &mut Pane> {
        let run = self.shown().run();
        self.wins[run].iter_mut().flat_map(|w| w.panes.iter_mut())
    }

    pub(super) fn pane_under(&self, x: f32, y: f32) -> Option<usize> {
        let sh = self.shown();
        if sh.n == 1 {
            return Some(0);
        }
        panes::at(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, x, y)
    }

    pub(super) fn pane_box(&self, pi: usize) -> (panes::Rect, bool) {
        let sh = self.shown();
        (sh.rect(pi, self.soft.workspace(self.w, self.h)), sh.n > 1)
    }

    pub(super) fn edge_under(&self, x: f32, y: f32) -> Option<panes::Edge> {
        let sh = self.shown();
        sh.group?;
        panes::edge_at(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, x, y)
    }

    pub(super) fn split_on_screen(&self) -> bool {
        let sh = self.shown();
        sh.group.is_some() && sh.n > 1
    }

    pub(super) fn min_track(&self, a: panes::Axis) -> i32 {
        let (w, h) = self.soft.min_pane(panes::MIN_COLS, panes::MIN_ROWS);
        if a == panes::Axis::Cols { w } else { h }
    }

    pub(super) fn split_resized(&mut self) {
        self.resize_panes(false);
        self.dirty = true;
        self.note_session();
    }

    pub(super) fn edge_press(&mut self, e: panes::Edge, time: u32) {
        let sh = self.shown();
        let Some(g) = sh.group else { return };
        if self.edge_click != 0 && time.wrapping_sub(self.edge_click) < DOUBLE_CLICK_MS {
            self.edge_click = 0;
            if self.groups[g].tracks.even_edge(sh.kind, sh.n, e) {
                self.split_resized();
            }
            return;
        }
        self.edge_click = time;
        let Some(start) = panes::edge_pos(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, e) else { return };
        let at = if e.axis == panes::Axis::Cols { self.mouse.0 } else { self.mouse.1 };
        self.edge_drag = Some(EdgeDrag { edge: e, group: self.groups[g].id, grip: at - start as f32 });
        self.dirty = true;
    }

    pub(super) fn edge_move(&mut self, x: f32, y: f32) {
        let Some(d) = self.edge_drag else { return };
        let sh = self.shown();
        let Some(g) = sh.group.filter(|&g| self.groups[g].id == d.group) else {
            self.edge_drag = None;
            self.dirty = true;
            return;
        };
        let at = if d.edge.axis == panes::Axis::Cols { x } else { y };
        let (ws, min) = (self.soft.workspace(self.w, self.h), self.min_track(d.edge.axis));
        if panes::drag(&mut self.groups[g].tracks, sh.kind, sh.n, ws, d.edge, (at - d.grip).round() as i32, min) {
            self.split_resized();
        }
    }

    pub(super) fn grow_pane(&mut self, a: panes::Axis, dir: i32) {
        let sh = self.shown();
        let Some(g) = sh.group else { return };
        let (ws, min) = (self.soft.workspace(self.w, self.h), self.min_track(a));
        if panes::grow(&mut self.groups[g].tracks, sh.kind, sh.n, sh.focus, ws, (a, dir), min) {
            self.split_resized();
        }
    }

    pub(super) fn even_panes(&mut self) {
        if let Some(g) = self.shown().group
            && self.groups[g].tracks.uneven()
        {
            let sh = self.shown();
            self.groups[g].tracks.even_all(sh.kind, sh.n);
            self.split_resized();
        }
    }

    pub(super) fn switch_to(&mut self, i: usize) {
        let i = i.min(self.wins.len() - 1);
        (self.selecting, self.held, self.repeat, self.cross_down) = (false, None, None, None);
        let was = self.cur;
        if self.ui.focused && i != was && self.wins[i].group.is_some() && self.wins[i].group == self.wins[was].group {
            report_focus(self.wins[was].pane(), false);
            report_focus(self.wins[i].pane(), true);
        }
        self.cur = i;
        self.note_session();
        if i != was {
            let unfolded = self.wins[i].group.is_some_and(|g| std::mem::take(&mut self.groups[g].collapsed));
            if unfolded || self.groups.iter().any(|g| g.collapsed) {
                self.relist();
            }
        }
        (self.pane_hover, self.grid_hover) = (None, None);
        self.reveal_active();
        let run = self.shown().run();
        for w in &mut self.wins[run] {
            w.unread = false;
            for p in &mut w.panes {
                p.ctx_dirty = true;
                p.refresh.due = Some(Instant::now());
                p.read_dir();
            }
        }
        self.titled(i);
        self.soft.invalidate();
        self.side_dirty = true;
        self.dirty = true;
    }
}
