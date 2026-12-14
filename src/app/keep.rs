use std::path::PathBuf;

use super::*;
use crate::workspace::restore::{self, Saved, SavedGroup, SavedWin};

const DELAY: Duration = Duration::from_millis(1500);

fn axon_runs(pid: u32) -> bool {
    crate::os::proc::alive(pid) && crate::os::proc::same_program(pid)
}

pub(super) struct Plan {
    pub keep: bool,
    pub saved: Option<Saved>,
}

pub(super) fn plan(cfg: &Config, aids: bool) -> Plan {
    if !cfg.windows.restore || aids || restore::path().is_none() {
        return Plan { keep: false, saved: None };
    }
    let saved = restore::load();
    let mine = saved.as_ref().is_none_or(|s| restore::claims(s.owner, std::process::id(), axon_runs));
    Plan { keep: mine, saved: saved.filter(|_| mine) }
}

pub(super) fn folder(saved: &str) -> Option<PathBuf> {
    Some(PathBuf::from(saved)).filter(|p| !saved.is_empty() && p.is_dir()).or_else(crate::os::paths::home)
}

impl App {
    fn snapshot(&self) -> Saved {
        Saved {
            owner: std::process::id(),
            cur: self.cur,
            groups: self.groups.iter().map(|g| SavedGroup { name: g.name.clone(), color: g.color, collapsed: g.collapsed, kind: g.kind, tracks: g.tracks }).collect(),
            wins: self.wins.iter().map(|w| SavedWin { dir: w.pane().place.to_string_lossy().into_owned(), name: w.name.clone(), group: w.group }).collect(),
        }
    }

    pub(super) fn note_session(&mut self) {
        if self.keep_session && self.session_at.is_none() {
            self.session_at = Some(Instant::now() + DELAY);
        }
    }

    pub(super) fn tick_session(&mut self) {
        if self.session_at.is_some_and(|t| Instant::now() >= t) {
            self.save_session();
        }
    }

    pub(super) fn save_session(&mut self) {
        self.session_at = None;
        if self.keep_session {
            let _ = restore::save(&self.snapshot());
        }
    }

    pub(super) fn restore_session(&mut self, saved: &Saved) {
        for g in &saved.groups {
            self.groups_made += 1;
            self.groups.push(Group { id: self.groups_made as u32, name: g.name.clone(), color: g.color, collapsed: g.collapsed, kind: g.kind, tracks: g.tracks });
        }
        if let (Some(first), Some(w)) = (saved.wins.first(), self.wins.first_mut()) {
            (w.group, w.name) = (first.group, first.name.clone());
        }
        for w in saved.wins.iter().skip(1) {
            self.spawn_win(groups_ui::Spawn { dir: folder(&w.dir), group: w.group, name: w.name.clone(), ..groups_ui::Spawn::default() });
        }
        self.prune_groups();
        self.rebuild_side();
        self.switch_to(saved.cur);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_gone_opens_in_the_home_and_one_that_exists_opens_there() {
        let here = std::env::temp_dir();
        assert_eq!(folder(&here.to_string_lossy()), Some(here));
        let home = crate::os::paths::home();
        assert_eq!(folder("/this/folder/does/not/exist"), home);
        assert_eq!(folder(""), home);
    }

    #[test]
    fn a_run_with_a_debugging_aid_or_the_setting_off_keeps_nothing() {
        let off = Config { windows: config::WindowsCfg { restore: false, ..Default::default() }, ..Default::default() };
        let p = plan(&off, false);
        assert!(!p.keep && p.saved.is_none());
        let p = plan(&Config::default(), true);
        assert!(!p.keep && p.saved.is_none());
    }
}
