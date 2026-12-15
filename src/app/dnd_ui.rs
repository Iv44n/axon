use super::*;

impl App {
    pub(super) fn dnd_press(&mut self, part: window_list::Part, time: u32) {
        let grab = match part {
            window_list::Part::Row(w) => dnd::Grab::Win(w),
            window_list::Part::Head(g) => dnd::Grab::Group(g),
            _ => return,
        };
        let Some(r) = self.list_layout().and_then(|(lay, _)| lay.grab_box(grab)) else { return };
        let (x, y) = self.mouse;
        self.dnd = Some(Dnd { grab, time, press: (x, y), off: (x - r.0 as f32, y - r.1 as f32), size: (r.2, r.3), live: false, target: None, at: (x, y) });
    }

    pub(super) fn dnd_move(&mut self, x: f32, y: f32) -> bool {
        let Some(d) = self.dnd.as_ref() else { return false };
        if !d.live && !dnd::started(d.press, (x, y)) {
            return false;
        }
        let grab = d.grab;
        let target = self.list_layout().filter(|(_, (bx, by, bw, bh))| x >= *bx as f32 && x < (bx + bw) as f32 && y >= *by as f32 && y < (by + bh) as f32).and_then(|(lay, _)| lay.target(grab, x, y));
        let Some(d) = self.dnd.as_mut() else { return false };
        let changed = !d.live || d.target != target || d.at != (x, y);
        (d.live, d.at, d.target) = (true, (x, y), target);
        self.plat.set_cursor(cursor::GRABBING);
        if changed {
            self.side_hover = None;
            self.side_dirty = true;
            self.dirty = true;
        }
        true
    }

    pub(super) fn dnd_release(&mut self) -> bool {
        let Some(d) = self.dnd.take() else { return false };
        self.side_dirty = true;
        self.dirty = true;
        if !d.live {
            match d.grab {
                dnd::Grab::Win(w) => {
                    let id = self.wins[w].id;
                    let double = self.row_click.is_some_and(|(r, t)| r == id && d.time.wrapping_sub(t) < MULTI_CLICK_MS);
                    self.row_click = if double { None } else { Some((id, d.time)) };
                    self.go_to(w);
                    if double {
                        self.start_rename(w);
                    }
                }
                dnd::Grab::Group(g) => {
                    let id = self.groups[g].id;
                    let double = self.head_click.is_some_and(|(h, t)| h == id && d.time.wrapping_sub(t) < MULTI_CLICK_MS);
                    self.head_click = if double { None } else { Some((id, d.time)) };
                    self.fold(g);
                    if double {
                        self.open_group_dialog(Some(id), Vec::new());
                    }
                }
            }
            return true;
        }
        self.plat.set_cursor(cursor::POINTER);
        if let Some(to) = d.target {
            self.drop_on(d.grab, to);
        }
        true
    }

    pub(super) fn dnd_cancel(&mut self) {
        if let Some(d) = self.dnd.take()
            && d.live
        {
            self.plat.set_cursor(cursor::DEFAULT);
            self.side_dirty = true;
            self.dirty = true;
        }
    }

    pub(super) fn dnd_view(&self) -> Option<window_list::Dragging> {
        let d = self.dnd.as_ref().filter(|d| d.live)?;
        let (lay, region) = self.list_layout()?;
        let region = if self.tabs_on_top() {
            let r = lay.grab_box(d.grab)?;
            (region.0, r.1, region.2, r.3)
        } else {
            region
        };
        Some(window_list::Dragging { grab: d.grab, target: d.target, at: window_list::ghost_at(region, d.size, d.at, d.off) })
    }

    pub(super) fn drop_on(&mut self, grab: dnd::Grab, to: dnd::Target) {
        let before: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let Some(a) = dnd::arrange(&before, self.groups.len(), grab, to) else { return };
        let id = self.wins[self.cur].id;
        let moved = if let dnd::Grab::Win(w) = grab { Some((win_title(&self.wins[w]).to_string(), before[w].map(|g| self.groups[g].name.clone()))) } else { None };
        let mut wins: Vec<Option<Win>> = self.wins.drain(..).map(Some).collect();
        self.wins = a.order.iter().filter_map(|&i| wins.get_mut(i)?.take()).collect();
        let mut groups: Vec<Option<Group>> = self.groups.drain(..).map(Some).collect();
        self.groups = a.groups.iter().filter_map(|&g| groups.get_mut(g)?.take()).collect();
        for (w, g) in self.wins.iter_mut().zip(&a.group) {
            w.group = *g;
        }
        if let Some(g) = a.unfold {
            self.groups[g].collapsed = false;
        }
        self.cur = self.wins.iter().position(|w| w.id == id).unwrap_or(0);
        self.rebuild_side();
        if let (Some((title, was)), dnd::Grab::Win(w)) = (moved, grab) {
            let now = a.order.iter().position(|&i| i == w).and_then(|at| a.group[at]).map(|g| self.groups[g].name.clone());
            if was != now {
                let msg = match now {
                    Some(g) => groups::fill(tr(Str::ToastMoved), &[&title, &g]),
                    None => groups::fill(tr(Str::ToastUngrouped), &[&title]),
                };
                self.overlays.toast(&msg, None, 0, Instant::now());
            }
        }
    }
}
