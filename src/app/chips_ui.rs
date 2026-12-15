use super::*;

impl App {
    pub(super) fn chips_on(&self) -> bool {
        self.cfg.input.inline && !self.cfg.input.chips.is_empty()
    }

    pub(super) fn sync_flag(&self) {
        let on = self.chips_on();
        for f in self.wins.iter().flat_map(|w| &w.panes).filter_map(|p| p.flag.as_ref()) {
            if on {
                let _ = std::fs::write(f, b"");
            } else {
                let _ = std::fs::remove_file(f);
            }
        }
    }

    pub(super) fn context_due(&mut self, pi: usize, now: Instant) {
        if !self.chips_on() {
            return;
        }
        let r = &mut self.pane_mut(pi).refresh;
        let at = now.max(r.last + CONTEXT_EVERY);
        r.due = Some(r.due.map_or(at, |d| d.min(at)));
    }

    pub(super) fn tick_context(&mut self) {
        for pi in 0..self.shown().n {
            self.tick_pane_context(pi);
        }
    }

    pub(super) fn tick_pane_context(&mut self, pi: usize) {
        let (cur, pj) = self.shown().locate(pi);
        let pane = &mut self.wins[cur].panes[pj];
        let done = pane.refresh.done.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(c) = done
            && c != pane.ctx
        {
            let moved = c.cwd != pane.ctx.cwd;
            pane.ctx = c;
            pane.history.set_ctx(&pane.ctx);
            pane.ctx_dirty = true;
            self.dirty = true;
            if moved {
                pane.read_dir();
                self.titled(cur);
            }
        }
        if !self.chips_on() {
            let r = &mut self.wins[cur].panes[pj].refresh;
            (r.due, r.clock_at) = (None, None);
            return;
        }
        let now = Instant::now();
        let r = &self.wins[cur].panes[pj].refresh;
        if r.clock_at.is_none_or(|t| now >= t) && self.cfg.input.chips.contains(&Chip::Time) {
            if r.clock_at.is_some() {
                self.context_due(pi, now);
            }
            self.wins[cur].panes[pj].refresh.clock_at = Some(now + crate::os::time::until_next_minute());
        }
        let pane = &mut self.wins[cur].panes[pj];
        if pane.refresh.due.is_some_and(|d| now >= d) {
            if pane.refresh.running.swap(true, Ordering::AcqRel) {
                pane.refresh.due = Some(now + Duration::from_millis(200));
                return;
            }
            pane.refresh.due = None;
            pane.refresh.last = now;
            let probe = Probe { pid: pane.shell, cwd: pane.cwd.clone(), report: pane.report.clone(), clock24: self.cfg.input.clock24 };
            let (done, running, proxy) = (pane.refresh.done.clone(), pane.refresh.running.clone(), pane.proxy.clone());
            let spawned = std::thread::Builder::new().name("context".into()).spawn(move || {
                let c = context::gather(&probe);
                *done.lock().unwrap_or_else(PoisonError::into_inner) = Some(c);
                running.store(false, Ordering::Release);
                proxy.wake();
            });
            if spawned.is_err() {
                pane.refresh.running.store(false, Ordering::Release);
            }
        }
    }
}
