use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Line},
    term::cell::Flags,
};

use super::groups_ui::Spawn;
use super::*;
use crate::workspace::overview::{self, Card, Cmd, Overview};

const SEARCH_ROWS: usize = 30;

pub(super) fn pane_tail(p: &Pane, rows: usize, out: &mut String) -> bool {
    let Some(t) = p.term.try_lock_unfair() else { return false };
    term_tail(&t, rows, out);
    true
}

fn term_tail<L: alacritty_terminal::event::EventListener>(t: &Term<L>, rows: usize, out: &mut String) {
    let g = t.grid();
    let (lines, cols) = (t.screen_lines() as i32, t.columns());
    if lines == 0 || cols == 0 || rows == 0 {
        return;
    }
    let ink = |l: i32, c: usize| {
        let ch = g[Line(l)][Column(c)].c;
        ch != ' ' && ch != '\0'
    };
    let cursor = g.cursor.point.line.0.clamp(0, lines - 1);
    let end = (0..lines).rev().find(|&l| (0..cols).any(|c| ink(l, c))).map_or(cursor, |l| l.max(cursor));
    let start = (end + 1 - rows as i32).max(g.topmost_line().0);
    for l in start..=end {
        if l > start {
            out.push('\n');
        }
        let used = (0..cols).rev().find(|&c| ink(l, c)).map_or(0, |c| c + 1);
        for c in 0..used {
            let cell = &g[Line(l)][Column(c)];
            if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                out.push(if cell.c == '\0' { ' ' } else { cell.c });
            }
        }
    }
}

fn fill_cards(wins: &[Win], groups: &[Group], cur: usize, needle: &str, cards: &mut Vec<Card>, out: &mut Vec<overview::Group>, scratch: &mut String) {
    cards.resize_with(wins.len(), Card::default);
    for (i, (c, w)) in cards.iter_mut().zip(wins).enumerate() {
        c.id = w.id as u32;
        c.group = w.group.map(|g| g as u8);
        c.title.clear();
        c.title.push_str(win_title(w));
        c.meta.clear();
        c.meta.push_str(win_place(w));
        let branch = w.pane().ctx.get(Chip::Branch);
        if !branch.is_empty() {
            c.meta.push_str(" \u{b7} ");
            c.meta.push_str(branch);
        }
        c.status = pane_status(w.pane());
        c.unread = w.unread;
        c.panes = w.panes.len() as u16;
        c.current = i == cur;
        if needle.is_empty() {
            c.text_hit = false;
        } else {
            let (mut hit, mut busy) = (false, false);
            for p in &w.panes {
                scratch.clear();
                if !pane_tail(p, SEARCH_ROWS, scratch) {
                    busy = true;
                } else if overview::contains_ci(scratch, needle) {
                    hit = true;
                    break;
                }
            }
            if hit || !busy {
                c.text_hit = hit;
            }
        }
    }
    out.resize_with(groups.len(), overview::Group::default);
    for (o, g) in out.iter_mut().zip(groups) {
        o.name.clear();
        o.name.push_str(&g.name);
        o.color = g.color;
    }
}

pub(super) struct AppGrid<'a> {
    pub soft: &'a Soft,
    pub wins: &'a [Win],
    pub scratch: &'a mut Vec<u8>,
}

impl overlay::Grid for AppGrid<'_> {
    fn tail(&mut self, id: u32, rows: usize, out: &mut String) -> bool {
        let Some(w) = self.wins.iter().find(|w| w.id as u32 == id) else { return false };
        pane_tail(w.pane(), rows, out);
        w.pane().history.running()
    }

    fn text(&mut self, p: &mut Paint, x: i32, cy: i32, s: &str, scale: f32, c: [f32; 3]) {
        let (fx, fy) = (x + p.ox, cy + p.oy);
        if fx < 0 || fy < 0 {
            return;
        }
        let ch = |v: f32| (v * 255.0 + 0.5) as u8;
        let m = self.soft.small(scale);
        self.soft.paint_text(p.fb, fx as usize, fy as usize, s.chars(), pack(ch(c[0]), ch(c[1]), ch(c[2]), 255), false, &m, self.scratch);
    }

    fn metrics(&self, scale: f32) -> (i32, i32) {
        let m = self.soft.small(scale);
        (m.cell_w as i32, m.cell_h as i32)
    }
}

impl App {
    pub(super) fn overview_area(&self) -> crate::base::geom::Rect {
        let r = self.soft.workspace(self.w, self.h);
        (r.x, r.y, r.w, r.h)
    }

    pub(super) fn toggle_overview(&mut self) {
        if self.overlays.has(overview::TAG) {
            return self.close_overview();
        }
        let mut ov = Overview::new(Vec::new(), Vec::new(), self.overview_area());
        fill_cards(&self.wins, &self.groups, self.cur, "", &mut ov.cards, &mut ov.groups, &mut ov.text);
        ov.settle();
        self.open_overlay(overview::TAG, Box::new(ov));
    }

    pub(super) fn close_overview(&mut self) {
        if self.overlays.close(overview::TAG) {
            self.overlay_reply(Reply { closed: true, ..Reply::default() });
        }
    }

    pub(super) fn go_to(&mut self, i: usize) {
        self.close_overview();
        self.switch_to(i);
    }

    pub(super) fn sync_overview(&mut self) {
        let area = self.overview_area();
        let Some(ov) = self.overlays.with::<Overview>(overview::TAG) else { return };
        ov.area = area;
        let needle = std::mem::take(&mut ov.lower);
        fill_cards(&self.wins, &self.groups, self.cur, &needle, &mut ov.cards, &mut ov.groups, &mut ov.text);
        ov.lower = needle;
        ov.settle();
    }

    pub(super) fn overview_ran(&mut self, id: u32) {
        let Some(cmd) = Cmd::decode(id) else { return };
        match cmd {
            Cmd::Go(id) => {
                if let Some(i) = self.win_index(id as u64) {
                    self.switch_to(i);
                }
            }
            Cmd::Close(id) => self.close_wins(&[id as u64], None),
            Cmd::NewWindow => {
                self.spawn_win(Spawn::default());
                self.overlays.toast(tr(Str::OvToastNewWindow), None, 0, Instant::now());
            }
            Cmd::NewGroup(id) => self.open_group_dialog(None, id.into_iter().map(u64::from).collect()),
            Cmd::Move => {
                let dropped = self.overlays.with::<Overview>(overview::TAG).and_then(|ov| ov.dropped.take());
                if let Some((id, g)) = dropped
                    && let Some(wi) = self.win_index(id as u64)
                {
                    let gid = g.and_then(|g| self.groups.get(g)).map(|g| g.id);
                    if g.is_none() || gid.is_some() {
                        self.move_to_group(wi, gid);
                    }
                }
            }
            Cmd::EditGroup(g) => {
                if let Some(id) = self.groups.get(g as usize).map(|g| g.id) {
                    self.open_group_dialog(Some(id), Vec::new());
                }
            }
            Cmd::AddTo(g) => {
                if (g as usize) < self.groups.len() {
                    self.spawn_win(Spawn { group: Some(g as usize), ..Spawn::default() });
                    self.overlays.toast(tr(Str::OvToastAdded), None, 0, Instant::now());
                }
            }
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::{event::VoidListener, term::Config, vte::ansi::Processor};

    use super::*;

    fn term(cols: usize, rows: usize, output: &str) -> Term<VoidListener> {
        let mut t = Term::new(Config::default(), &session::Size { cols, rows }, VoidListener);
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new().advance(&mut t, output.as_bytes());
        t
    }

    fn tail(t: &Term<VoidListener>, rows: usize) -> String {
        let mut s = String::new();
        term_tail(t, rows, &mut s);
        s
    }

    #[test]
    fn the_tail_is_the_last_rows_of_text_with_the_blanks_cut() {
        let t = term(40, 10, "one\r\ntwo   \r\n\r\nfour\r\n$ ");
        assert_eq!(tail(&t, 3), "\nfour\n$");
        assert_eq!(tail(&t, 99), "one\ntwo\n\nfour\n$", "more than there is: everything, from the first row");
        assert_eq!(tail(&t, 1), "$");
        assert_eq!(tail(&t, 0), "");
    }

    #[test]
    fn rows_below_the_text_are_left_out_and_a_fresh_terminal_says_nothing() {
        let t = term(20, 24, "a\r\nb");
        assert_eq!(tail(&t, 3), "a\nb", "the 22 blank rows under the text are not part of it");
        assert_eq!(tail(&term(20, 24, ""), 5), "", "one empty row at the cursor");
        assert_eq!(tail(&term(20, 24, "a\r\n\r\n"), 3), "a\n\n");
    }

    #[test]
    fn the_history_above_the_screen_is_part_of_the_tail_and_wide_characters_are_whole() {
        let mut out = String::new();
        for i in 0..8 {
            out += &format!("line {i}\r\n");
        }
        let t = term(30, 4, &(out + "last"));
        assert_eq!(tail(&t, 3), "line 6\nline 7\nlast", "scrolled off the screen, still in the scrollback");
        let w = term(10, 3, "a\u{4e2d}b");
        assert_eq!(tail(&w, 1), "a\u{4e2d}b", "the spacer cell after a wide character is not a space");
    }
}
