use super::*;

impl App {
    pub(super) fn wl_event(&mut self, ev: Event) {
        match ev {
            Event::Configure { w, h, square } => {
                let was = (self.w, self.h, self.ui.maximized);
                self.ui.maximized = square;
                if w > 0 && h > 0 && (w as u32, h as u32) != (self.w, self.h) {
                    (self.w, self.h) = (w as u32, h as u32);
                    self.relayout();
                }
                if (self.w, self.h, self.ui.maximized) != was {
                    self.set_geometry();
                }
                self.dirty = true;
            }
            Event::Focus(f) => {
                self.ui.focused = f;
                if !f {
                    self.repeat = None;
                }
                report_focus(self.wins[self.cur].pane(), f);
                self.dirty = true;
            }
            Event::Close => self.quit = true,
            Event::FrameDone => {}
            #[cfg(target_os = "linux")]
            Event::Keymap(text) => {
                if let Some(x) = self.xkb.as_mut() {
                    x.set_keymap(&text);
                }
            }
            #[cfg(target_os = "linux")]
            Event::Modifiers { depressed, latched, locked, group } => {
                if let Some(x) = self.xkb.as_mut() {
                    x.update_mods(depressed, latched, locked, group);
                }
            }
            Event::RepeatInfo { rate, delay } => (self.rate, self.delay) = (rate, delay),
            Event::KeyboardLeave => self.repeat = None,
            #[cfg(target_os = "linux")]
            Event::Key { key, pressed } => self.on_key(key, pressed),
            Event::Press { key, repeat } => {
                if !repeat || self.press_repeats {
                    self.press_repeats = self.handle_key(&key);
                }
            }
            #[cfg(not(target_os = "linux"))]
            Event::Keymap(_) | Event::Modifiers { .. } | Event::Key { .. } => {}
            Event::Scroll { pixels, clicks } => self.on_scroll(pixels, clicks),
            Event::PointerMove { x, y } => self.on_pointer_move(x, y),
            Event::PointerLeave => {
                if !self.overlays.is_empty() {
                    let g = self.geo();
                    let r = self.overlays.pointer(-1e4, -1e4, g);
                    self.overlay_reply(Reply { cursor: None, ..r });
                }
                self.hover = Hit::Client;
                if let Some(p) = self.panel.as_mut() {
                    let e = p.pointer(-1.0, -1.0);
                    self.panel_effect(e);
                }
                self.hosts_pointer(-1.0, -1.0);
                if self.side_hover.take().is_some() {
                    self.side_dirty = true;
                    self.dirty = true;
                }
                if self.pane_hover.take().is_some() || self.close_hot {
                    self.close_hot = false;
                    self.dirty = true;
                }
                if self.edge_drag.is_none() && self.edge_hover.take().is_some() {
                    self.dirty = true;
                }
                if let Some((pi, r)) = self.grid_hover.take()
                    && pi < self.shown().n
                    && self.chips_on()
                    && self.pane(pi).chips.block_of(r).is_some()
                {
                    self.dirty = true;
                }
                if self.ui.hover != 0 || self.ui.down {
                    (self.ui.hover, self.ui.down) = (0, false);
                    self.dirty = true;
                }
            }
            Event::PointerButton { button, pressed, time } => {
                let b = match button {
                    BTN_LEFT => 0,
                    BTN_MIDDLE => 1,
                    BTN_RIGHT => 2,
                    _ => return,
                };
                if self.overlay_button(b, pressed, time) {
                    return;
                }
                if b == 0 && !pressed {
                    self.rename_release();
                }
                if b == 0 && pressed && self.rename.is_some() && self.rename_press(self.mouse.0, self.mouse.1, time) {
                    return;
                }
                if b == 2 && pressed && self.open_context_menu(self.mouse.0, self.mouse.1) {
                    return;
                }
                if b == 1 && pressed && self.middle_click_close() {
                    return;
                }
                if self.panel.is_some() && b == 0 && self.panel_button(pressed) {
                    return;
                }
                if self.hosts.is_some() && b == 0 && self.hosts_button(pressed, time) {
                    return;
                }
                if pressed
                    && self.hover == Hit::Client
                    && let Some(pi) = self.pane_under(self.mouse.0, self.mouse.1)
                {
                    self.set_focus(pi);
                }
                if !self.report_button(b, pressed) && b == 0 {
                    self.on_button(pressed, time);
                }
            }
        }
    }
}
