use super::*;

pub(super) const BTN_LEFT: u32 = 0x110;

pub(super) const BTN_RIGHT: u32 = 0x111;

pub(super) const BTN_MIDDLE: u32 = 0x112;

pub(super) const DOUBLE_CLICK_MS: u32 = 400;

pub(super) const MULTI_CLICK_MS: u32 = 350;

pub(super) const WHEEL_LINES: f32 = 3.0;

pub(super) fn cursor_for(hit: Hit) -> u32 {
    match hit {
        Hit::Close | Hit::Minimize | Hit::Maximize | Hit::Settings | Hit::SideBtn | Hit::NewGroup | Hit::Hosts => cursor::POINTER,
        Hit::Edge(e) => match e {
            EDGE_TOP => cursor::N_RESIZE,
            EDGE_BOTTOM => cursor::S_RESIZE,
            EDGE_LEFT => cursor::W_RESIZE,
            EDGE_RIGHT => cursor::E_RESIZE,
            e if e == EDGE_TOP | EDGE_LEFT => cursor::NW_RESIZE,
            e if e == EDGE_TOP | EDGE_RIGHT => cursor::NE_RESIZE,
            e if e == EDGE_BOTTOM | EDGE_LEFT => cursor::SW_RESIZE,
            _ => cursor::SE_RESIZE,
        },
        Hit::Title | Hit::Side | Hit::Prefs => cursor::DEFAULT,
        Hit::Client => cursor::TEXT,
    }
}

impl App {
    pub(super) fn drag_pane(&self) -> usize {
        self.drag.min(self.shown().n - 1)
    }

    pub(super) fn viewport_cell(&self, pi: usize) -> (usize, usize, Side) {
        let cw = self.cw as f32;
        let (rect, framed) = self.pane_box(pi);
        let g = self.soft.grid(rect, framed);
        let (cols, rows) = self.pane(pi).size;
        let fx = ((self.mouse.0 - g.x as f32) / cw).max(0.0);
        let col = (fx as usize).min(cols - 1);
        let row = self.soft.row_at(pi, self.mouse.1).min(rows - 1);
        (col, row, if fx.fract() < 0.5 { Side::Left } else { Side::Right })
    }

    pub(super) fn row_line(&self, pi: usize, row: usize) -> i32 {
        let fold = self.pane(pi).view.fold();
        if fold.rows == 0 {
            let off = self.pane(pi).term.lock().grid().display_offset();
            return row as i32 - off as i32;
        }
        fold.line(row).unwrap_or(fold.floor)
    }

    pub(super) fn cell_at(&self, pi: usize) -> (Point, Side) {
        let (col, row, side) = self.viewport_cell(pi);
        (Point::new(Line(self.row_line(pi, row)), Column(col)), side)
    }

    pub(super) fn reporting(&self, pi: usize) -> bool {
        let shift = self.mods().shift;
        !shift && mouse::reporting(*self.pane(pi).term.lock().mode())
    }

    pub(super) fn report(&mut self, pi: usize, ev: mouse::Event) -> bool {
        let (col, row, _) = self.viewport_cell(pi);
        let screen = self.row_line(pi, row).clamp(0, self.pane(pi).size.1 as i32 - 1) as usize;
        let mods = self.mods();
        let (wi, pj) = self.shown().locate(pi);
        let pane = &self.wins[wi].panes[pj];
        let mode = *pane.term.lock().mode();
        let Some(r) = mouse::encode(mode, ev, mods, col, screen) else { return false };
        self.reported = (col, row);
        pane.pty.notify(r.bytes().to_vec());
        true
    }

    pub(super) fn report_button(&mut self, b: u8, pressed: bool) -> bool {
        if pressed {
            if self.hover != Hit::Client || self.held.is_some() {
                return false;
            }
            let Some(pi) = self.pane_under(self.mouse.0, self.mouse.1).filter(|&pi| self.reporting(pi)) else { return false };
            (self.held, self.drag) = (Some(b), pi);
            self.pane(pi).term.lock().selection = None;
            self.dirty = true;
            self.report(pi, mouse::Event::Press(b));
            true
        } else if self.held == Some(b) {
            self.held = None;
            self.report(self.drag_pane(), mouse::Event::Release(b));
            true
        } else {
            false
        }
    }

    pub(super) fn on_pointer_move(&mut self, x: f32, y: f32) {
        let (ml, mt, _) = geom::margins(self.ui.maximized);
        let (x, y) = (x - ml as f32, y - mt as f32);
        self.mouse = (x, y);
        if self.rename_drag(x) {
            return;
        }
        if !self.overlays.is_empty() {
            let g = self.geo();
            let r = self.overlays.pointer(x, y, g);
            if self.overlay_owns(x, y) {
                self.dnd_cancel();
                self.overlay_reply(r);
                if self.hover != Hit::Client || self.ui.hover != 0 || self.side_hover.is_some() {
                    (self.hover, self.ui.hover, self.side_hover) = (Hit::Client, 0, None);
                    self.side_dirty = true;
                    self.dirty = true;
                }
                if let Some(p) = self.panel.as_mut() {
                    let e = p.pointer(-1.0, -1.0);
                    self.panel_effect(e);
                }
                self.hosts_pointer(-1.0, -1.0);
                return;
            }
            self.overlay_cursor = None;
            self.overlay_reply(Reply { cursor: None, ..r });
        }
        if self.dnd_move(x, y) {
            return;
        }
        if self.edge_drag.is_some() {
            self.edge_move(x, y);
            return;
        }
        if let Some(p) = self.panel.as_mut() {
            let e = p.pointer(x, y);
            self.panel_effect(e);
        }
        self.hosts_pointer(x, y);
        let target = if self.held.is_some() || self.selecting {
            Some(self.drag_pane())
        } else if self.hover == Hit::Client {
            self.pane_under(x, y)
        } else {
            None
        };
        if let Some(pi) = target.filter(|&pi| self.held.is_some() || self.reporting(pi)) {
            let (col, row, _) = self.viewport_cell(pi);
            if (col, row) != self.reported {
                self.report(pi, mouse::Event::Move(self.held));
            }
            if self.held.is_some() {
                return;
            }
        }
        if self.selecting {
            let pi = self.drag_pane();
            let (p, side) = self.cell_at(pi);
            if let Some(sel) = self.pane(pi).term.lock().selection.as_mut() {
                sel.update(p, side);
            }
            self.dirty = true;
            return;
        }
        let mut now = chrome::hit(x, y, self.w, self.h, self.ui.maximized, self.ui.side != 0);
        let part = self.side_part_at(x, y);
        let in_panel = self.side_box().is_some_and(|(bx, by, bw, bh)| x >= bx as f32 && x < (bx + bw) as f32 && y >= by as f32 && y < (by + bh) as f32);
        if (now == Hit::Client && in_panel) || (now == Hit::Title && part.is_some()) {
            now = Hit::Side;
        }
        if now == Hit::Client && self.in_prefs(x, y) {
            now = Hit::Prefs;
        }
        if part != self.side_hover {
            self.side_hover = part;
            self.side_dirty = true;
            self.dirty = true;
        }
        if now != self.hover {
            self.hover = now;
            if now.button() != self.ui.hover {
                self.ui.hover = now.button();
                self.dirty = true;
            }
        }
        let row = if now == Hit::Client { self.pane_under(x, y).map(|pi| (pi, self.viewport_cell(pi).1)) } else { None };
        if row != self.grid_hover {
            let n = self.shown().n;
            let block = |h: Option<(usize, usize)>| h.filter(|&(pi, _)| pi < n).and_then(|(pi, r)| self.pane(pi).chips.block_of(r).map(|b| (pi, b)));
            if self.chips_on() && block(row) != block(self.grid_hover) {
                self.dirty = true;
            }
            self.grid_hover = row;
        }
        let hp = if now == Hit::Client && self.shown().n > 1 { self.pane_under(x, y) } else { None };
        let hot = hp.is_some_and(|pi| panes::close_box(self.pane_box(pi).0).contains(x, y));
        if (hp, hot) != (self.pane_hover, self.close_hot) {
            (self.pane_hover, self.close_hot) = (hp, hot);
            self.dirty = true;
        }
        let edge = if now == Hit::Client && hp.is_none() { self.edge_under(x, y) } else { None };
        if edge != self.edge_hover {
            self.edge_hover = edge;
            self.dirty = true;
        }
        let shape = if hot {
            cursor::POINTER
        } else if let Some(e) = edge {
            if e.axis == panes::Axis::Cols { cursor::COL_RESIZE } else { cursor::ROW_RESIZE }
        } else if now == Hit::Prefs && self.hosts.is_some() {
            self.hosts_cursor()
        } else if now == Hit::Prefs {
            self.prefs_cursor()
        } else if part.is_some() {
            cursor::POINTER
        } else {
            cursor_for(now)
        };
        self.plat.set_cursor(shape);
    }

    pub(super) fn on_button(&mut self, pressed: bool, time: u32) {
        if !pressed {
            if self.dnd_release() {
                return;
            }
            if self.edge_drag.take().is_some() {
                self.edge_hover = self.edge_under(self.mouse.0, self.mouse.1);
                self.dirty = true;
                return;
            }
            self.selecting = false;
            if let Some((pi, p)) = self.click.take() {
                self.click_caret(pi, p);
            }
            if let Some(pi) = self.cross_down.take()
                && self.close_hot && self.pane_hover == Some(pi)
            {
                let (wi, pj) = self.shown().locate(pi);
                self.close_pane_asked(wi, pj);
            }
            if self.ui.down {
                self.ui.down = false;
                self.dirty = true;
                match self.hover {
                    Hit::Close => self.quit = true,
                    Hit::Minimize => self.plat.minimize(),
                    Hit::Maximize => self.plat.toggle_maximized(),
                    Hit::Settings => self.toggle_settings(),
                    Hit::SideBtn => self.toggle_side(),
                    Hit::NewGroup => self.group_dialog_here(),
                    Hit::Hosts => self.toggle_hosts(),
                    _ => {}
                }
            }
            return;
        }
        self.click = None;
        match self.hover {
            Hit::Close | Hit::Minimize | Hit::Maximize | Hit::Settings | Hit::SideBtn | Hit::NewGroup | Hit::Hosts => {
                self.ui.down = true;
                self.dirty = true;
            }
            Hit::Title if self.title_click != 0 && time.wrapping_sub(self.title_click) < DOUBLE_CLICK_MS => {
                self.title_click = 0;
                self.plat.toggle_maximized();
            }
            Hit::Title => {
                self.title_click = time;
                self.plat.begin_move();
            }
            Hit::Edge(edges) => self.plat.begin_resize(edges),
            Hit::Prefs => {}
            Hit::Side => match self.side_hover {
                Some(part @ (window_list::Part::Row(_) | window_list::Part::Head(_))) => self.dnd_press(part, time),
                Some(window_list::Part::Close(i)) => self.close_wins(&[self.wins[i].id], None),
                Some(window_list::Part::New) => self.new_win(),
                Some(window_list::Part::NewGroup) => self.group_dialog_here(),
                Some(window_list::Part::Pane(wi, pi)) => {
                    self.go_to(wi);
                    self.set_focus(pi);
                }
                Some(window_list::Part::ClosePane(wi, pi)) => self.close_pane_asked(wi, pi),
                None => {}
            },
            Hit::Client => {
                let Some(pi) = self.pane_under(self.mouse.0, self.mouse.1) else {
                    if let Some(e) = self.edge_under(self.mouse.0, self.mouse.1) {
                        self.edge_press(e, time);
                    }
                    return;
                };
                if self.close_hot && self.pane_hover == Some(pi) {
                    self.cross_down = Some(pi);
                    return;
                }
                let n = if self.grid_click.0 != 0 && time.wrapping_sub(self.grid_click.0) < MULTI_CLICK_MS {
                    self.grid_click.1 % 3 + 1
                } else {
                    0
                };
                self.grid_click = (time, n);
                let ty = match n {
                    1 => SelectionType::Semantic,
                    2 => SelectionType::Lines,
                    _ => SelectionType::Simple,
                };
                let (p, side) = self.cell_at(pi);
                self.pane(pi).term.lock().selection = Some(Selection::new(ty, p, side));
                self.click = (n == 0).then_some((pi, p));
                (self.selecting, self.drag) = (true, pi);
                self.dirty = true;
            }
        }
    }

    pub(super) fn click_caret(&mut self, pi: usize, p: Point) {
        if pi >= self.shown().n || self.reporting(pi) || self.cell_at(pi).0 != p {
            return;
        }
        let pane = self.pane(pi);
        if pane.history.running() || pane.history.latest().is_none() {
            return;
        }
        let mut t = pane.term.lock();
        let Some(keys) = caret::keys(&t, p) else { return };
        t.selection = None;
        drop(t);
        pane.pty.notify(keys);
        self.dirty = true;
    }

    pub(super) fn on_scroll(&mut self, pixels: f32, clicks: i32) {
        if self.in_prefs(self.mouse.0, self.mouse.1) && !self.overlay_owns(self.mouse.0, self.mouse.1) {
            let px = if clicks != 0 { clicks * settings::WHEEL_PX } else { pixels.round() as i32 };
            let e = self.panel.as_mut().map_or(Effect::None, |p| p.scroll_by(px));
            self.panel_effect(e);
            if self.hosts.is_some() {
                let px = if clicks != 0 { clicks * crate::hosts::panel::WHEEL_PX } else { pixels.round() as i32 };
                self.hosts_scroll(px);
            }
            return;
        }
        if self.overlays.is_open() {
            let dy = if clicks != 0 { clicks as f32 * WHEEL_LINES * self.ch as f32 } else { pixels };
            let (g, (x, y)) = (self.geo(), self.mouse);
            let r = self.overlays.scroll(dy, x, y, g);
            self.overlay_reply(r);
            return;
        }
        if self.scroll_tabs(pixels, clicks) {
            return;
        }
        self.scroll_acc -= if clicks != 0 { clicks as f32 * WHEEL_LINES } else { pixels / self.ch as f32 };
        let lines = self.scroll_acc.trunc() as i32;
        if lines == 0 {
            return;
        }
        self.scroll_acc -= lines as f32;
        let pi = if self.hover == Hit::Client { self.pane_under(self.mouse.0, self.mouse.1) } else { None }.unwrap_or(self.shown().focus);
        if self.hover == Hit::Client && self.reporting(pi) {
            for _ in 0..lines.unsigned_abs() {
                self.report(pi, mouse::Event::Wheel(lines > 0));
            }
            return;
        }
        let pane = self.pane(pi);
        let mode = *pane.term.lock().mode();
        if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let k = match (lines > 0, mode.contains(TermMode::APP_CURSOR)) {
                (true, true) => &b"\x1bOA"[..],
                (true, false) => &b"\x1b[A"[..],
                (false, true) => &b"\x1bOB"[..],
                (false, false) => &b"\x1b[B"[..],
            };
            for _ in 0..lines.unsigned_abs() {
                pane.pty.notify(k);
            }
        } else {
            pane.term.lock().scroll_display(Scroll::Delta(lines));
            self.dirty = true;
        }
    }
}
