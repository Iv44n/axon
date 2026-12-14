use super::*;

pub(super) fn side_box(soft: &Soft) -> Option<(i32, i32, i32, i32)> {
    let (x0, y0, x1, y1) = soft.side_rect()?;
    let (ox, oy) = soft.origin();
    Some((x0 as i32 - ox as i32, y0 as i32 - oy as i32, (x1 - x0) as i32, (y1 - y0) as i32))
}

pub(super) fn pane_status(p: &Pane) -> window_list::Status {
    if running(p) {
        window_list::Status::Running
    } else if let Some(a) = p.history.agent() {
        window_list::Status::Agent(a, p.agent_state)
    } else if p.history.remote().is_some() {
        window_list::Status::Remote
    } else if p.history.failed() {
        window_list::Status::Failed
    } else {
        window_list::Status::Idle
    }
}

pub(super) fn pane_label(out: &mut String, i: usize, p: &Pane) {
    use std::fmt::Write;
    let _ = write!(out, "{} {}", tr(Str::Pane), i + 1);
    if own_title(&p.title) {
        let _ = write!(out, " \u{b7} {}", p.title);
    }
}

pub(super) fn tabs_span(w: u32) -> (i32, i32) {
    (chrome::TABS_X0 as i32, w as i32 - chrome::TABS_FROM_RIGHT as i32)
}

pub(super) fn docks(w: &config::WindowsCfg, prefs_w: u32, ww: u32) -> (Dock, Dock) {
    let right = w.tabs == config::TabsPos::Right;
    let side = if w.side && w.tabs != config::TabsPos::Top { fit_side(ww, w.side_w, prefs_w) } else { 0 };
    (Dock { w: side, left: !right }, Dock { w: prefs_w, left: right })
}

pub(super) const TAB_SCROLL_PX: f32 = 40.0;

pub(super) const MIN_GRID: u32 = 120;

pub(super) fn fit_side(ww: u32, side: u32, prefs_w: u32) -> u32 {
    if side + prefs_w + MIN_GRID <= ww { side } else { 0 }
}

pub(super) fn fill_items(items: &mut window_list::Items, wins: &[Win], cur: usize, top: bool, edit: Editing) {
    items.clear();
    for (i, w) in wins.iter().enumerate() {
        let title = if edit.is_some_and(|(wi, _)| wi == i) { "" } else { win_title(w) };
        let badge = if top && w.panes.len() > 1 { w.panes.len() } else { 0 };
        items.push_win(title, i == cur, w.unread, badge, window_list::Status::of(w.panes.iter().map(pane_status)));
        if w.panes.len() > 1 {
            for (j, p) in w.panes.iter().enumerate() {
                items.push_pane(i == cur && j == w.focus, pane_status(p), |t| pane_label(t, j, p));
            }
        }
    }
}

pub(super) fn group_items(groups: &[Group], wins: &[Win]) -> Vec<GroupItem> {
    groups
        .iter()
        .enumerate()
        .map(|(g, x)| {
            let members = || wins.iter().filter(move |w| w.group == Some(g));
            GroupItem {
                id: x.id,
                name: x.name.clone(),
                color: x.color,
                collapsed: x.collapsed,
                count: members().map(|w| w.panes.len()).sum(),
                busy: x.collapsed && members().any(|w| w.panes.iter().any(running)),
                label_w: 0,
            }
        })
        .collect()
}

pub(super) type Editing<'a> = Option<(usize, &'a field::Field)>;

pub(super) fn edit_of(f: &field::Field) -> window_list::Edit<'_> {
    window_list::Edit { text: f.text(), caret: f.caret(), sel: f.selection() }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_side(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], right: bool, look: window_list::Look, edit: Editing, scratch: &mut Vec<u8>) {
    let (Some(rect), Some(b)) = (soft.side_rect(), side_box(soft)) else { return };
    soft.clear_rect(fb, rect);
    window_list::paint(soft, fb, b, !right, tr(Str::Windows), entries, groups, items, look, scratch);
    if let Some((wi, f)) = edit {
        window_list::paint_rename(soft, fb, window_list::Layout::Side { x0: b.0, y0: b.1, w: b.2, entries }, wi, &edit_of(f), look.hover, scratch);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_tabs(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], (w, first): (u32, usize), look: window_list::Look, edit: Editing, scratch: &mut Vec<u8>) {
    let (ox, oy) = soft.origin();
    let (x0, x1) = tabs_span(w);
    soft.clear_rect(fb, (ox + x0 as usize, oy, ox + x1 as usize, oy + chrome::TITLE_H));
    window_list::paint_top(soft, fb, (x0, x1), first, entries, groups, items, look, scratch);
    if let Some((wi, f)) = edit {
        window_list::paint_rename(soft, fb, window_list::Layout::Top { x0, x1, entries, groups, first }, wi, &edit_of(f), look.hover, scratch);
    }
}

pub(super) fn spin_side(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], look: window_list::Look) {
    let Some(b) = side_box(soft) else { return };
    window_list::paint_spin(soft, fb, window_list::Layout::Side { x0: b.0, y0: b.1, w: b.2, entries }, b.1 + b.3, entries, groups, items, look);
}

pub(super) fn spin_tabs(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], (w, first): (u32, usize), look: window_list::Look) {
    let (x0, x1) = tabs_span(w);
    let lay = window_list::Layout::Top { x0, x1, entries, groups, first };
    window_list::paint_spin(soft, fb, lay, 0, entries, groups, items, look);
}

impl App {
    pub(super) fn side_box(&self) -> Option<(i32, i32, i32, i32)> {
        side_box(&self.soft)
    }

    pub(super) fn tabs_on_top(&self) -> bool {
        self.cfg.windows.tabs == config::TabsPos::Top
    }

    pub(super) fn list_layout(&self) -> Option<(window_list::Layout<'_>, (i32, i32, i32, i32))> {
        if self.tabs_on_top() {
            let (x0, x1) = tabs_span(self.w);
            let lay = window_list::Layout::Top { x0, x1, entries: &self.entries, groups: &self.gitems, first: self.strip_first };
            return Some((lay, (x0, 0, x1 - x0, chrome::TITLE_H as i32 - 1)));
        }
        let (bx, by, bw, bh) = self.side_box()?;
        Some((window_list::Layout::Side { x0: bx, y0: by, w: bw, entries: &self.entries }, (bx, by, bw, bh)))
    }

    pub(super) fn side_part_at(&self, x: f32, y: f32) -> Option<window_list::Part> {
        let (lay, (bx, by, bw, bh)) = self.list_layout()?;
        if x < bx as f32 || x >= (bx + bw) as f32 || y < by as f32 || y >= (by + bh) as f32 {
            return None;
        }
        lay.hit(x, y)
    }

    pub(super) fn set_tabs(&mut self, pos: config::TabsPos) {
        let mut windows = self.cfg.windows.clone();
        windows.tabs = pos;
        if pos != config::TabsPos::Top {
            windows.side = true;
        }
        let msg = match pos {
            config::TabsPos::Left => Str::ToastPanelLeft,
            config::TabsPos::Right => Str::ToastPanelRight,
            config::TabsPos::Top => Str::ToastTabsTop,
        };
        let saved = config::save(&[("windows.tabs", Some(format!("{:?}", pos.name()))), ("windows.side", Some(windows.side.to_string()))]);
        self.cfg.windows = windows;
        self.relist();
        if let Some(p) = self.panel.as_mut() {
            p.follow_tabs(&self.cfg.windows);
            self.prefs_dirty = true;
        }
        self.relayout();
        match saved {
            Ok(_) => self.overlays.toast(tr(msg), None, 0, Instant::now()),
            Err(e) => self.overlays.toast(&format!("{}{e}", tr(Str::NotSaved)), None, 0, Instant::now()),
        }
    }

    pub(super) fn toggle_side(&mut self) {
        if self.tabs_on_top() {
            self.toast(tr(Str::ToastNoPanel));
            return;
        }
        self.cfg.windows.side = !self.cfg.windows.side;
        self.side_hover = None;
        if let Some(p) = self.panel.as_mut() {
            p.follow_windows(&self.cfg.windows);
            self.prefs_dirty = true;
        }
        self.relayout();
    }

    pub(super) fn rebuild_side(&mut self) {
        let id = self.wins[self.cur].id;
        self.wins.sort_by_key(|w| w.group.unwrap_or(usize::MAX));
        self.cur = self.wins.iter().position(|w| w.id == id).unwrap_or(0);
        self.resize_panes(false);
        let seen = self.shown().run();
        for w in &mut self.wins[seen] {
            w.unread = false;
        }
        self.dnd_cancel();
        self.relist();
        if self.hosts.is_some() {
            self.hosts_refresh();
        }
    }

    pub(super) fn relist(&mut self) {
        self.note_session();
        let of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let folded: Vec<bool> = self.groups.iter().map(|g| g.collapsed).collect();
        let panes: Vec<usize> = self.wins.iter().map(|w| w.panes.len()).collect();
        self.entries = if self.tabs_on_top() { window_list::top_entries(&of, &folded, self.cur) } else { window_list::entries(&of, &folded, &panes, Some(self.cur)) };
        self.refresh_groups();
        self.reveal_active();
        self.side_hover = None;
        self.side_dirty = true;
        self.dirty = true;
    }

    pub(super) fn reveal_active(&mut self) {
        let cur = self.cur;
        let Some(k) = self.entries.iter().position(|e| matches!(e, window_list::Entry::Row { win, .. } if *win == cur)) else { return };
        let first = match self.list_layout() {
            Some((lay @ window_list::Layout::Top { .. }, _)) => lay.reveal(k),
            _ => return,
        };
        if first != self.strip_first {
            self.strip_first = first;
            self.side_dirty = true;
            self.dirty = true;
        }
    }

    pub(super) fn scroll_tabs(&mut self, pixels: f32, clicks: i32) -> bool {
        let (x, y) = self.mouse;
        let over = match self.list_layout() {
            Some((window_list::Layout::Top { .. }, (bx, by, bw, bh))) => x >= bx as f32 && x < (bx + bw) as f32 && y >= by as f32 && y < (by + bh) as f32,
            _ => false,
        };
        if !over {
            return false;
        }
        self.strip_acc += pixels;
        let by = if clicks != 0 { clicks } else { (self.strip_acc / TAB_SCROLL_PX).trunc() as i32 };
        self.strip_acc -= by as f32 * TAB_SCROLL_PX;
        let first = self.list_layout().map_or(self.strip_first, |(lay, _)| lay.scroll(by));
        if first != self.strip_first {
            self.strip_first = first;
            self.side_hover = None;
            self.side_dirty = true;
            self.dirty = true;
        }
        true
    }

    pub(super) fn refresh_groups(&mut self) {
        self.gitems = group_items(&self.groups, &self.wins);
        window_list::measure(&mut self.gitems, &self.soft);
    }

    pub(super) fn prune_groups(&mut self) {
        let mut of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        groups::prune(&mut self.groups, &mut of);
        for (w, g) in self.wins.iter_mut().zip(of) {
            w.group = g;
        }
    }

    pub(super) fn new_group(&mut self) {
        self.groups_made += 1;
        let color = groups::next_color(&self.groups.iter().map(|g| g.color).collect::<Vec<_>>());
        self.groups.push(Group { id: self.groups_made as u32, name: format!("{} {}", tr(Str::GroupName), self.groups_made), color, collapsed: false, kind: panes::Kind::Single, tracks: panes::Tracks::EVEN });
        self.wins[self.cur].group = Some(self.groups.len() - 1);
        self.prune_groups();
        self.rebuild_side();
    }

    pub(super) fn ungroup(&mut self) {
        self.move_to_group(self.cur, None);
    }

    pub(super) fn fold(&mut self, g: usize) {
        if let Some(group) = self.groups.get_mut(g) {
            group.collapsed = !group.collapsed;
            self.rebuild_side();
        }
    }

    pub(super) fn spinning(&self) -> bool {
        (self.tabs_on_top() || self.soft.side_rect().is_some()) && self.wins.iter().any(|w| w.panes.iter().any(running))
    }

    pub(super) fn tick_spin(&mut self) {
        if self.spin_at.is_some_and(|t| Instant::now() >= t) {
            self.spin_at = None;
            self.spin_due = true;
            self.dirty = true;
        }
    }
}
