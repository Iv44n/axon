use super::*;

pub(super) const KS_ESCAPE: u32 = 0xff1b;

pub(super) const KS_PAGE_UP: u32 = 0xff55;

pub(super) const KS_PAGE_DOWN: u32 = 0xff56;

pub(super) const KS_HOME: u32 = 0xff50;

pub(super) const KS_END: u32 = 0xff57;

pub(super) const KS_KP_ADD: u32 = 0xffab;

pub(super) const KS_KP_SUBTRACT: u32 = 0xffad;

pub(super) const KS_KP_0: u32 = 0xffb0;

pub(super) const KS_LEFT: u32 = 0xff51;

pub(super) const KS_UP: u32 = 0xff52;

pub(super) const KS_RIGHT: u32 = 0xff53;

pub(super) const KS_DOWN: u32 = 0xff54;

impl App {
    pub(super) fn mods(&self) -> Mods {
        #[cfg(target_os = "linux")]
        return self.xkb.as_ref().map(|x| x.mods()).unwrap_or_default();
        #[cfg(windows)]
        return crate::platform::win32::mods();
    }

    #[cfg(target_os = "linux")]
    pub(super) fn on_key(&mut self, code: u32, pressed: bool) {
        if !pressed {
            if self.repeat.as_ref().is_some_and(|r| r.code == code) {
                self.repeat = None;
            }
            return;
        }
        let Some(xkb) = self.xkb.as_mut() else { return };
        let repeats = xkb.repeats(code);
        let Some(key) = xkb.press(code) else { return };
        let done = self.handle_key(&key);
        self.repeat = (done && repeats && self.rate > 0)
            .then(|| Repeat { code, key, at: Instant::now() + Duration::from_millis(self.delay.max(0) as u64) });
    }

    pub(super) fn tick_repeat(&mut self) {
        let now = Instant::now();
        let Some(r) = self.repeat.as_mut().filter(|r| now >= r.at) else { return };
        r.at = now + Duration::from_secs_f64(1.0 / self.rate.max(1) as f64);
        let key = r.key.clone();
        self.handle_key(&key);
    }

    pub(super) fn handle_key(&mut self, k: &Key) -> bool {
        if k.sym == KS_ESCAPE && self.dnd.as_ref().is_some_and(|d| d.live) {
            self.dnd_cancel();
            return true;
        }
        if self.overlays.is_open() {
            let g = self.geo();
            let r = self.overlays.key(k, g, &mut PlatClip(&mut self.plat));
            let closed = r.closed;
            self.overlay_reply(r);
            return !closed;
        }
        if let Some(keep) = self.rename_key(k) {
            return keep;
        }
        if self.f2_rename(k) {
            return false;
        }
        let m = k.mods;
        if m.ctrl && !m.alt && !m.shift && k.sym == 0x2c {
            self.toggle_settings();
            return false;
        }
        if m.ctrl && !m.alt && !m.shift && matches!(k.sym, 0x6b | 0x4b) {
            self.open_palette();
            return false;
        }
        let docked = self.panel.as_ref().is_some_and(|p| p.focus);
        let hosts_keys = self.hosts.as_ref().is_some_and(|h| h.focused);
        if m.ctrl && !m.alt && !m.shift && k.sym == 0x20 {
            self.split(panes::Dir::Auto);
            return false;
        }
        let letter = char::from_u32(k.sym).map(|c| c.to_ascii_lowercase());
        if m.alt && !m.ctrl {
            let last = self.wins.len() - 1;
            match (letter, k.sym) {
                (Some('n'), _) => {
                    self.new_win();
                    return false;
                }
                (Some('w'), _) if m.shift => {
                    self.close_pane_asked(self.cur, self.wins[self.cur].focus);
                    return false;
                }
                (Some('w'), _) => {
                    self.close_wins(&[self.wins[self.cur].id], None);
                    return false;
                }
                (Some('b'), _) => {
                    self.toggle_side();
                    return false;
                }
                (Some('o'), _) => {
                    self.toggle_overview();
                    return false;
                }
                (Some('h'), _) if !m.shift => {
                    self.toggle_hosts();
                    return false;
                }
                (Some('g'), _) if m.shift => self.ungroup(),
                (Some('g'), _) => {
                    self.group_dialog_here();
                    return false;
                }
                (_, 0x5c) => {
                    self.split(panes::Dir::Cols);
                    return false;
                }
                (_, 0x2d) => {
                    self.split(panes::Dir::Rows);
                    return false;
                }
                (_, 0x2c) => self.cycle_pane(-1),
                (_, 0x2e) => self.cycle_pane(1),
                (_, KS_LEFT | KS_RIGHT | KS_UP | KS_DOWN) if m.shift && !docked && self.split_on_screen() => match k.sym {
                    KS_RIGHT => self.grow_pane(panes::Axis::Cols, 1),
                    KS_LEFT => self.grow_pane(panes::Axis::Cols, -1),
                    KS_UP => self.grow_pane(panes::Axis::Rows, 1),
                    _ => self.grow_pane(panes::Axis::Rows, -1),
                },
                (_, 0x3d) if self.split_on_screen() => {
                    self.even_panes();
                    return false;
                }
                (_, 0x5b) => self.switch_to(if self.cur == 0 { last } else { self.cur - 1 }),
                (_, 0x5d) => self.switch_to(if self.cur == last { 0 } else { self.cur + 1 }),
                (_, d @ 0x31..=0x39) if ((d - 0x31) as usize) < self.wins.len() => self.switch_to((d - 0x31) as usize),
                _ if docked => return self.panel_key(k),
                _ if hosts_keys => return self.hosts_key(k),
                _ => return false,
            }
            return true;
        }
        if m.ctrl && m.shift {
            match letter {
                Some('c') => return self.copy(),
                Some('v') => return self.paste(),
                Some('q') => {
                    self.quit = true;
                    return true;
                }
                Some('r') => {
                    self.reload();
                    return false;
                }
                _ => {}
            }
        }
        if docked {
            return self.panel_key(k);
        }
        if hosts_keys {
            return self.hosts_key(k);
        }
        if m.ctrl && !m.alt {
            match k.sym {
                0x3d | 0x2b | KS_KP_ADD => return self.zoom(self.base_px + 1.0),
                0x2d | KS_KP_SUBTRACT => return self.zoom(self.base_px - 1.0),
                0x30 | KS_KP_0 => return self.zoom(self.cfg_px),
                _ => {}
            }
        }
        if m.shift && !m.ctrl && !m.alt {
            let scroll = match k.sym {
                KS_PAGE_UP => Some(Scroll::PageUp),
                KS_PAGE_DOWN => Some(Scroll::PageDown),
                KS_HOME => Some(Scroll::Top),
                KS_END => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(s) = scroll {
                self.wins[self.cur].pane().term.lock().scroll_display(s);
                self.dirty = true;
                return true;
            }
        }
        let pane = self.wins[self.cur].pane();
        let mode = *pane.term.lock().mode();
        let Some(bytes) = input::encode_key(k, mode) else { return false };
        let mut t = pane.term.lock();
        if t.grid().display_offset() > 0 {
            t.scroll_display(Scroll::Bottom);
        }
        t.selection = None;
        drop(t);
        pane.pty.notify(bytes);
        self.dirty = true;
        true
    }

    pub(super) fn panel_key(&mut self, k: &Key) -> bool {
        let Some(p) = self.panel.as_mut() else { return false };
        let e = p.key(k);
        self.panel_effect(e);
        self.panel.is_some()
    }

    pub(super) fn paste(&mut self) -> bool {
        let Some(text) = self.plat.clipboard_text() else { return true };
        let text = text.replace('\x1b', "");
        let pane = self.wins[self.cur].pane();
        let bracketed = pane.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        if bracketed {
            pane.pty.notify(format!("\x1b[200~{text}\x1b[201~").into_bytes());
        } else {
            pane.pty.notify(text.replace("\r\n", "\r").replace('\n', "\r").into_bytes());
        }
        true
    }

    pub(super) fn copy(&mut self) -> bool {
        let text = self.wins[self.cur].pane().term.lock().selection_to_string();
        if let Some(t) = text {
            self.plat.set_clipboard(&t);
        }
        true
    }
}
