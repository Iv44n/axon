use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Running,
    Agent(Agent, State),
    Remote,
    Failed,
}

impl Status {
    pub fn of(panes: impl IntoIterator<Item = Status>) -> Status {
        panes.into_iter().fold(Status::Idle, |a, s| if s.rank() > a.rank() { s } else { a })
    }

    pub(super) fn rank(self) -> u8 {
        match self {
            Status::Idle => 0,
            Status::Failed => 1,
            Status::Agent(_, State::Waiting) => 4,
            Status::Agent(..) | Status::Remote => 2,
            Status::Running => 3,
        }
    }
}

pub const SPIN_MS: u128 = 800;

pub const SPIN_EVERY_MS: u64 = 40;

pub fn spin_phase(ms: u128) -> f32 {
    (ms % SPIN_MS) as f32 / SPIN_MS as f32
}

pub struct PaneItem<'a> {
    pub title: &'a str,
    pub active: bool,
    pub status: Status,
}

pub struct Item<'a> {
    pub title: &'a str,
    pub selected: bool,
    pub unread: bool,
    pub badge: usize,
    pub status: Status,
}

#[derive(Clone, Copy)]
pub(super) struct Span(u32, u32);

pub(super) struct WinRow {
    pub(super) title: Span,
    pub(super) selected: bool,
    pub(super) unread: bool,
    pub(super) badge: usize,
    pub(super) status: Status,
    pub(super) first: u32,
}

pub(super) struct PaneRow {
    pub(super) title: Span,
    pub(super) active: bool,
    pub(super) status: Status,
}

#[derive(Default)]
pub struct Items {
    pub(super) text: String,
    pub(super) wins: Vec<WinRow>,
    pub(super) panes: Vec<PaneRow>,
}

impl Items {
    pub fn clear(&mut self) {
        self.text.clear();
        self.wins.clear();
        self.panes.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.wins.len()
    }

    pub fn push_win(&mut self, title: &str, selected: bool, unread: bool, badge: usize, status: Status) {
        let title = self.put(|t| t.push_str(title));
        self.wins.push(WinRow { title, selected, unread, badge, status, first: self.panes.len() as u32 });
    }

    pub fn push_pane(&mut self, active: bool, status: Status, label: impl FnOnce(&mut String)) {
        let title = self.put(label);
        self.panes.push(PaneRow { title, active, status });
    }

    pub fn win(&self, i: usize) -> Item<'_> {
        let w = &self.wins[i];
        Item { title: self.str(w.title), selected: w.selected, unread: w.unread, badge: w.badge, status: w.status }
    }

    pub fn pane(&self, win: usize, idx: usize) -> PaneItem<'_> {
        let p = &self.panes[self.wins[win].first as usize + idx];
        PaneItem { title: self.str(p.title), active: p.active, status: p.status }
    }

    pub(super) fn put(&mut self, write: impl FnOnce(&mut String)) -> Span {
        let start = self.text.len();
        write(&mut self.text);
        Span(start as u32, (self.text.len() - start) as u32)
    }

    pub(super) fn str(&self, s: Span) -> &str {
        &self.text[s.0 as usize..(s.0 + s.1) as usize]
    }
}
