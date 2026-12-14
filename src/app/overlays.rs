use super::*;

impl App {
    pub(super) fn geo(&self) -> Geo {
        Geo { w: self.w as i32, h: self.h as i32, square: self.ui.maximized }
    }

    pub(super) fn grab_input(&mut self) {
        (self.selecting, self.held, self.repeat) = (false, None, None);
        self.dnd_cancel();
        self.wins[self.cur].pane().term.lock().selection = None;
        if let Some(p) = self.panel.as_mut() {
            let e = p.release();
            self.panel_effect(e);
        }
        if let Some(h) = self.hosts.as_mut() {
            h.release();
        }
    }

    pub(super) fn open_overlay(&mut self, tag: u32, o: Box<dyn Overlay>) {
        self.grab_input();
        self.overlays.open(tag, o);
        self.dirty = true;
    }

    pub(super) fn demo_overlay(&mut self, kind: &str) -> bool {
        if kind == "palette" {
            self.open_palette();
            return true;
        }
        self.grab_input();
        let g = self.geo();
        let ok = overlay_demo::open(kind, &mut self.overlays, g, Instant::now());
        self.dirty |= ok;
        ok
    }

    pub(super) fn overlay_reply(&mut self, r: Reply) {
        if r.redraw || r.closed {
            self.dirty = true;
        }
        if r.closed {
            self.soft.invalidate();
            self.repeat = None;
            if self.overlays.is_empty() {
                self.overlay_cursor = None;
                self.plat.set_cursor(cursor_for(self.hover));
            }
        }
        if let Some(c) = r.cursor.filter(|&c| Some(c) != self.overlay_cursor) {
            self.overlay_cursor = Some(c);
            self.plat.set_cursor(match c {
                overlay::Cursor::Default => cursor::DEFAULT,
                overlay::Cursor::Pointer => cursor::POINTER,
                overlay::Cursor::Text => cursor::TEXT,
            });
        }
        if let Some(ran) = r.ran {
            self.overlay_ran(ran);
        }
    }

    pub(super) fn overlay_ran(&mut self, ran: Ran) {
        match ran.tag {
            catalog::TAG => {
                if let Some(cmd) = Cmd::from_id(ran.id) {
                    self.run_cmd(cmd);
                }
            }
            overlay_demo::TAG => {
                eprintln!("axon: demo overlay ran command {}", ran.id);
                self.overlays.toast(tr(Str::OvToastClosed), Some(tr(Str::OvUndo)), overlay_demo::CMD_UNDO, Instant::now());
            }
            overview::TAG => self.overview_ran(ran.id),
            overlay::TOAST => self.toast_ran(ran.id),
            ctxmenu::TAG => self.menu_ran(ran.id),
            hosts_ui::MENU_TAG => self.hosts_menu_ran(ran.id),
            group_dialog::TAG => self.dialog_ran(ran.id),
            _ => {}
        }
    }

    pub(super) fn open_palette(&mut self) {
        let wins: Vec<catalog::WinInfo> = self.wins.iter().map(|w| catalog::WinInfo { id: w.id, title: win_title(w).to_string(), place: win_place(w).to_string(), group: w.group }).collect();
        let groups = group_items(&self.groups, &self.wins);
        let sh = self.shown();
        let split = if self.split_on_screen() { panes::dims_of(sh.kind, sh.n, &sh.tracks) } else { (1, 1) };
        let hosts = self.host_infos();
        let state = catalog::State { wins: &wins, hosts: &hosts, groups: &groups, cur: self.cur, panes: sh.n, split, overview: true };
        let list = catalog::build(&state);
        self.open_overlay(catalog::TAG, Box::new(Picker::new(list)));
    }

    pub(super) fn run_cmd(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::NewWindow => self.new_win(),
            Cmd::NewGroup => self.group_dialog_here(),
            Cmd::NewPane => self.split(panes::Dir::Auto),
            Cmd::SplitCols => self.split(panes::Dir::Cols),
            Cmd::SplitRows => self.split(panes::Dir::Rows),
            Cmd::Overview => self.toggle_overview(),
            Cmd::TogglePanel => self.toggle_side(),
            Cmd::Tabs(pos) => self.set_tabs(pos),
            Cmd::HistorySearch => self.type_into_shell(b"\x12"),
            Cmd::ClearScreen => self.type_into_shell(b"\x0c"),
            Cmd::Settings => self.open_settings(),
            Cmd::Hosts => self.open_hosts(),
            Cmd::Ssh(i) => self.connect_host(i as usize, false),
            Cmd::CloseWindow => self.close_wins(&[self.wins[self.cur].id], None),
            Cmd::ClosePane => self.close_pane_asked(self.cur, self.wins[self.cur].focus),
            Cmd::Ungroup => self.ungroup(),
            Cmd::Wider => self.grow_pane(panes::Axis::Cols, 1),
            Cmd::Narrower => self.grow_pane(panes::Axis::Cols, -1),
            Cmd::Taller => self.grow_pane(panes::Axis::Rows, 1),
            Cmd::Shorter => self.grow_pane(panes::Axis::Rows, -1),
            Cmd::EvenPanes => self.even_panes(),
            Cmd::Window(id) => {
                if let Some(i) = self.wins.iter().position(|w| catalog::short(w.id) == id) {
                    self.switch_to(i);
                }
            }
            Cmd::Group(id) => {
                if let Some(g) = groups::index_of(&self.groups, id)
                    && let Some(i) = self.wins.iter().position(|w| w.group == Some(g))
                {
                    self.switch_to(i);
                }
            }
            Cmd::Fold(id) => {
                if let Some(g) = groups::index_of(&self.groups, id) {
                    self.fold(g);
                }
            }
        }
    }

    pub(super) fn type_into_shell(&mut self, bytes: &'static [u8]) {
        let pane = self.wins[self.cur].pane();
        let mut t = pane.term.lock();
        if t.grid().display_offset() > 0 {
            t.scroll_display(Scroll::Bottom);
        }
        t.selection = None;
        drop(t);
        pane.pty.notify(bytes);
        self.dirty = true;
    }

    pub(super) fn overlay_button(&mut self, button: u8, pressed: bool, time: u32) -> bool {
        let (x, y) = self.mouse;
        if !self.overlay_owns(x, y) {
            return false;
        }
        if button == 0 {
            if !pressed {
                self.dnd_cancel();
            }
            let g = self.geo();
            let r = self.overlays.button(Click { x, y, pressed, time }, g);
            self.overlay_reply(r);
        }
        true
    }

    pub(super) fn overlay_owns(&self, x: f32, y: f32) -> bool {
        if self.overlays.is_empty() {
            return false;
        }
        if self.overlays.on_toast(x, y, self.geo()) {
            return true;
        }
        if !self.overlays.is_open() {
            return false;
        }
        if self.overlays.top() == Some(overview::TAG) {
            return geom::inside(self.overview_area(), x, y);
        }
        match chrome::hit(x, y, self.w, self.h, self.ui.maximized, self.ui.side != 0) {
            Hit::Client | Hit::Side | Hit::Prefs | Hit::Settings | Hit::SideBtn | Hit::NewGroup | Hit::Hosts => true,
            Hit::Title => self.side_part_at(x, y).is_some(),
            Hit::Close | Hit::Minimize | Hit::Maximize | Hit::Edge(_) => false,
        }
    }
}
