use super::*;

#[derive(Clone, Copy, Debug)]
pub enum Cap<'a> {
    Text(&'a str),
    Icon(Icon),
}

pub const KBD_H: i32 = 17;

pub(super) const KBD_PAD: i32 = 5;

pub const KBD_GAP: i32 = 3;

pub fn kbd_width(t: &Text, cap: Cap) -> i32 {
    2 + 2 * KBD_PAD
        + match cap {
            Cap::Text(s) => t.width(s, PX_KBD),
            Cap::Icon(_) => 9,
        }
}

pub fn kbd(p: &mut Paint, t: &Text, x: i32, cy: i32, cap: Cap, a: f32) -> i32 {
    let w = kbd_width(t, cap);
    let y = cy - KBD_H / 2;
    p.rrect((x, y, w, KBD_H), 4.0, WHITE, 0.04 * a);
    p.outline((x, y, w, KBD_H), 4.0, WHITE, 0.07 * a);
    p.shape((x + 2, y + KBD_H - 2, x + w - 2, y + KBD_H - 1), WHITE, 0.07 * a, &|_, _| 1.0);
    match cap {
        Cap::Text(s) => t.draw(p, x + 1 + KBD_PAD, cy - 1, s, Ink::new(PX_KBD, fg()).alpha(a)),
        Cap::Icon(i) => icons::paint(p, i, (x as f32 + w as f32 / 2.0, cy as f32 - 1.0), 10.0, 1.7, fg(), a),
    }
    w
}

pub fn kbd_row(p: &mut Paint, t: &Text, right: i32, cy: i32, shortcut: &str, a: f32) -> i32 {
    let keys = || shortcut.split('+').filter(|k| !k.is_empty());
    let total: i32 = keys().map(|k| kbd_width(t, Cap::Text(k))).sum::<i32>() + KBD_GAP * keys().count().saturating_sub(1) as i32;
    let mut x = right - total;
    for k in keys() {
        x += kbd(p, t, x, cy, Cap::Text(k), a) + KBD_GAP;
    }
    right - total
}

pub const BTN_H: i32 = 34;

pub(super) const BTN_PAD: i32 = 16;

pub fn button_width(t: &Text, label: &str) -> i32 {
    t.width(label, PX) + 2 * BTN_PAD
}

pub fn button(p: &mut Paint, t: &Text, (x, y, w, h): Rect, label: &str, primary: bool, lit: bool) {
    if primary {
        p.rrect((x, y, w, h), 9.0, [if lit { 1.0 } else { 0.957 }; 3], 1.0);
    } else {
        p.rrect((x, y, w, h), 9.0, WHITE, if lit { 0.12 } else { 0.07 });
    }
    let ink = if primary { [0.067, 0.067, 0.075] } else { fg() };
    t.draw(p, x + (w - t.width(label, PX)) / 2, y + h / 2, label, Ink::new(PX, ink).medium());
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Clicks {
    pub(super) time: u32,
    pub(super) n: u8,
}

pub const MULTI_CLICK_MS: u32 = 350;

impl Clicks {
    pub fn press(&mut self, time: u32) -> u8 {
        self.n = if self.n > 0 && time.wrapping_sub(self.time) < MULTI_CLICK_MS { self.n % 3 + 1 } else { 1 };
        self.time = time;
        self.n
    }
}
