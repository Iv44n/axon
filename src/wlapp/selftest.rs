//! `AXON_SELFTEST=<folder>` (ADR 0039): the app tests itself, for CI, where nobody is there to look. It runs the real
//! window and shell: types a command through the same path a key takes, waits for what the shell prints, moves to
//! another directory, puts text on the clipboard and reads it back, maximizes and restores the window, on Windows drags
//! it by a corner and by its title bar with the system's own mouse, lets it idle
//! and counts the CPU it uses and the memory it holds, then writes
//! `selftest.txt` (what happened, and `RESULT: ok` or `RESULT: FAILED`) and `frame.argb` (the window's pixels: the
//! width and the height as two little-endian `u32`, then each pixel's `u32`) into the folder and exits with 0 or 1.
//! Nothing here runs unless the variable is set.
use std::{
    fmt::Write as _,
    path::PathBuf,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Line, Point},
};

use super::*;

/// The CPU time this process has used, in milliseconds.
fn cpu_ms() -> u64 {
    #[cfg(windows)]
    return crate::win::cpu_ms();
    // `utime` and `stime` of /proc/self/stat (fields 14 and 15, after the command in parentheses), in clock ticks of 10 ms.
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| {
            let f: Vec<&str> = s.rsplit_once(')')?.1.split_whitespace().collect();
            Some((f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?) * 10)
        })
        .unwrap_or(0);
}

/// The memory this process holds in RAM, in kilobytes.
fn resident_kb() -> u64 {
    #[cfg(windows)]
    return crate::win::resident_kb();
    #[cfg(not(windows))]
    return std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix("kB")?.trim().parse().ok()))
        .unwrap_or(0);
}

/// A command whose output only exists if the shell ran it: the sum is the shell's, not part of what is typed.
const COMMAND: &str = if cfg!(windows) { "echo (\"axon-selftest-\" + 6 * 7)" } else { "echo axon-selftest-$((6*7))" };
const MARK: &str = "axon-selftest-42";
/// Where the second command takes the shell, and what the pane's directory ends in once it is there.
const CD: &str = if cfg!(windows) { "Set-Location $env:TEMP" } else { "cd /tmp" };
const CD_ENDS: [&str; 2] = ["temp", "tmp"];
/// How long the window settles after the last step, and how long it is then left alone to be counted.
const SETTLE: Duration = Duration::from_secs(1);
const IDLE: Duration = Duration::from_secs(3);
/// The most CPU an idle window may use in `IDLE`: the rule is none; this is a margin for the system's own noise.
const IDLE_CPU_MAX_MS: u64 = 150;
/// How long the whole run may take before it is a failure.
const LIMIT: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_millis(200);
/// How long a dragged window may take to be where the pointer took it.
#[cfg(windows)]
const DRAG_WAIT: Duration = Duration::from_secs(2);

/// What the window is pulled by: its bottom right corner (`win.rs` resizes it) or its title bar (it moves).
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Corner,
    Title,
}

/// The drags, in order, and how far the pointer goes in each: the corner inwards first (the window gets smaller, so the
/// move that follows keeps it on a small screen). Windows only: on Wayland the compositor moves and resizes the window,
/// which a test inside it cannot hold.
#[cfg(windows)]
const DRAGS: [(Grip, i32, i32); 2] = [(Grip::Corner, -120, -80), (Grip::Title, 60, 40)];

/// A drag under way: the window's rectangle before it, where the button went down and where the pointer then was.
#[cfg(windows)]
#[derive(Clone, Copy, Default)]
struct Pull {
    rect: [i32; 4],
    at: (i32, i32),
    cursor: (i32, i32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Let the shell print its first prompt and the window its first frame.
    Start,
    WaitOutput,
    WaitDir,
    WaitMaximized,
    WaitRestored,
    /// The button goes down on the grip of drag `n` (`DRAGS`), the pointer moves, the button comes up, and the window is
    /// looked at.
    #[cfg(windows)]
    DragPress(usize),
    #[cfg(windows)]
    DragMove(usize),
    #[cfg(windows)]
    DragRelease(usize),
    #[cfg(windows)]
    WaitDragged(usize),
    /// Nothing happens for `SETTLE`, then the CPU time is noted ...
    Settle,
    /// ... and nothing happens for `IDLE`, then it is noted again.
    Idle,
}

pub struct Run {
    dir: PathBuf,
    start: Instant,
    /// When `tick` looks again.
    pub next: Instant,
    phase: Phase,
    phase_at: Instant,
    /// The process's CPU time (ms) when the idle count started.
    cpu0: u64,
    #[cfg(windows)]
    pull: Pull,
    log: String,
}

impl Run {
    /// A run when `AXON_SELFTEST` names a folder, none otherwise.
    pub fn from_env() -> Option<Run> {
        let dir = std::env::var_os("AXON_SELFTEST").filter(|d| !d.is_empty())?;
        let now = Instant::now();
        Some(Run {
            dir: PathBuf::from(dir),
            start: now,
            next: now + Duration::from_secs(2),
            phase: Phase::Start,
            phase_at: now,
            cpu0: 0,
            #[cfg(windows)]
            pull: Pull::default(),
            log: String::new(),
        })
    }
}

impl App {
    /// The text of the pane on screen, history and all.
    fn selftest_text(&self) -> String {
        let t = self.wins[self.cur].pane().term.lock();
        let g = t.grid();
        let (top, bottom) = (Line(-(g.history_size() as i32)), Line(g.screen_lines() as i32 - 1));
        t.bounds_to_string(Point::new(top, Column(0)), Point::new(bottom, Column(g.columns().saturating_sub(1))))
    }

    /// Types `line` and Enter as keys, as a keyboard would.
    fn selftest_type(&mut self, line: &str) {
        for c in line.chars() {
            self.handle_key(&Key { sym: c as u32, text: c.to_string(), mods: Mods::default() });
        }
        self.handle_key(&Key { sym: 0xff0d, text: "\r".into(), mods: Mods::default() });
    }

    /// Where to press to pull the window by `grip`, in buffer pixels: the bottom right corner, or a point of the title
    /// bar with nothing on it.
    #[cfg(windows)]
    fn selftest_grip(&self, grip: Grip) -> Option<(i32, i32)> {
        let (ml, mt, _) = chrome::margins(self.ui.maximized);
        let at = |x: f32, y: f32| chrome::hit(x, y, self.w, self.h, self.ui.maximized, self.ui.side != 0);
        let (x, y) = match grip {
            Grip::Corner => {
                let (x, y) = (self.w as f32 - 2.0, self.h as f32 - 2.0);
                (at(x, y) == Hit::Edge(EDGE_BOTTOM | EDGE_RIGHT)).then_some((x, y))?
            }
            Grip::Title => {
                let y = chrome::TITLE_H as f32 / 2.0;
                // From the middle outwards, in eighths of the width.
                let x = [4, 3, 5, 2, 6, 1, 7].map(|k| (self.w * k / 8) as f32).into_iter().find(|&x| at(x, y) == Hit::Title && self.side_part_at(x, y).is_none())?;
                (x, y)
            }
        };
        Some((x as i32 + ml as i32, y as i32 + mt as i32))
    }

    /// One step of the run: called by the loop whenever `Run::next` is due.
    pub(super) fn tick_selftest(&mut self) {
        let Some(mut run) = self.selftest.take() else { return };
        let now = Instant::now();
        if now < run.next {
            self.selftest = Some(run);
            return;
        }
        run.next = now + STEP;
        let ms = |t: Instant| now.duration_since(t).as_millis();
        let phase = run.phase;
        match phase {
            Phase::Start => {
                let _ = writeln!(run.log, "window: {}x{} (grid {}x{}), shell: {}", self.w, self.h, self.cols, self.rows, session::shell_path());
                self.selftest_type(COMMAND);
                (run.phase, run.phase_at) = (Phase::WaitOutput, now);
            }
            Phase::WaitOutput if self.selftest_text().contains(MARK) => {
                let _ = writeln!(run.log, "shell: ran `{COMMAND}` and printed {MARK} after {} ms", ms(run.phase_at));
                self.selftest_type(CD);
                (run.phase, run.phase_at) = (Phase::WaitDir, now);
            }
            Phase::WaitDir if CD_ENDS.iter().any(|e| self.wins[self.cur].pane().dir.to_lowercase().ends_with(e)) => {
                let _ = writeln!(run.log, "directory: the pane says {:?} after {} ms", self.wins[self.cur].pane().dir, ms(run.phase_at));
                let text = "axon-clip \u{e9}\u{4e2d}\nsecond line";
                self.plat.set_clipboard(text);
                match self.plat.clipboard_text() {
                    Some(back) if back == text => {
                        let _ = writeln!(run.log, "clipboard: written and read back");
                    }
                    other => return self.selftest_end(run, Some(format!("clipboard: wrote {text:?}, read {other:?}"))),
                }
                self.plat.toggle_maximized();
                (run.phase, run.phase_at) = (Phase::WaitMaximized, now);
            }
            Phase::WaitMaximized if self.ui.maximized => {
                let _ = writeln!(run.log, "maximize: now {}x{} after {} ms", self.w, self.h, ms(run.phase_at));
                self.plat.toggle_maximized();
                (run.phase, run.phase_at) = (Phase::WaitRestored, now);
            }
            Phase::WaitRestored if !self.ui.maximized => {
                let _ = writeln!(run.log, "restore: back to {}x{} after {} ms", self.w, self.h, ms(run.phase_at));
                #[cfg(windows)]
                {
                    (run.phase, run.phase_at) = (Phase::DragPress(0), now);
                }
                #[cfg(not(windows))]
                {
                    (run.phase, run.phase_at, run.next) = (Phase::Settle, now, now + SETTLE);
                }
            }
            #[cfg(windows)]
            Phase::DragPress(n) => {
                let grip = DRAGS[n].0;
                let Some((x, y)) = self.selftest_grip(grip) else {
                    return self.selftest_end(run, Some(format!("drag: no {grip:?} to take the window by in {}x{}", self.w, self.h)));
                };
                let rect = self.plat.screen_rect();
                let at = (rect[0] + x, rect[1] + y);
                run.pull = Pull { rect, at, cursor: at };
                if !self.plat.selftest_mouse(at.0, at.1, Some(true)) {
                    return self.selftest_end(run, Some("drag: the system refused the mouse input (SendInput)".into()));
                }
                (run.phase, run.phase_at) = (Phase::DragMove(n), now);
            }
            #[cfg(windows)]
            Phase::DragMove(n) => {
                // Where the press really put the pointer: the window follows it from there.
                run.pull.cursor = crate::win::cursor_pos();
                let (_, dx, dy) = DRAGS[n];
                self.plat.selftest_mouse(run.pull.at.0 + dx, run.pull.at.1 + dy, None);
                run.phase = Phase::DragRelease(n);
            }
            #[cfg(windows)]
            Phase::DragRelease(n) => {
                let (_, dx, dy) = DRAGS[n];
                self.plat.selftest_mouse(run.pull.at.0 + dx, run.pull.at.1 + dy, Some(false));
                (run.phase, run.phase_at) = (Phase::WaitDragged(n), now);
            }
            #[cfg(windows)]
            Phase::WaitDragged(n) => {
                let grip = DRAGS[n].0;
                let (r0, r) = (run.pull.rect, self.plat.screen_rect());
                let c = crate::win::cursor_pos();
                let (dx, dy) = (c.0 - run.pull.cursor.0, c.1 - run.pull.cursor.1);
                let want = match grip {
                    Grip::Corner => [r0[0], r0[1], r0[2] + dx, r0[3] + dy],
                    Grip::Title => [r0[0] + dx, r0[1] + dy, r0[2] + dx, r0[3] + dy],
                };
                if r == want && (dx, dy) != (0, 0) {
                    let _ = writeln!(run.log, "drag by the {grip:?}: the pointer went ({dx}, {dy}) and the window followed, {r0:?} -> {r:?} (now {}x{})", self.w, self.h);
                    if n + 1 < DRAGS.len() {
                        (run.phase, run.phase_at) = (Phase::DragPress(n + 1), now);
                    } else {
                        (run.phase, run.phase_at, run.next) = (Phase::Settle, now, now + SETTLE);
                    }
                } else if now.duration_since(run.phase_at) > DRAG_WAIT {
                    let what = format!("drag by the {grip:?}: the pointer went ({dx}, {dy}) from {:?}, the window {r0:?} -> {r:?}, wanted {want:?}", run.pull.cursor);
                    return self.selftest_end(run, Some(what));
                }
            }
            Phase::Settle => {
                run.cpu0 = cpu_ms();
                (run.phase, run.phase_at, run.next) = (Phase::Idle, now, now + IDLE);
            }
            Phase::Idle => {
                let used = cpu_ms().saturating_sub(run.cpu0);
                let _ = writeln!(run.log, "idle: {used} ms of CPU in {} ms; resident memory {:.1} MB", ms(run.phase_at), resident_kb() as f64 / 1024.0);
                let failure = (used > IDLE_CPU_MAX_MS).then(|| format!("an idle window used {used} ms of CPU in {} ms (the most is {IDLE_CPU_MAX_MS})", ms(run.phase_at)));
                return self.selftest_end(run, failure);
            }
            _ => {}
        }
        if now.duration_since(run.start) > LIMIT {
            let what = format!("no progress past {phase:?} in {} s", LIMIT.as_secs());
            return self.selftest_end(run, Some(what));
        }
        self.selftest = Some(run);
    }

    /// Writes the report and the frame, and ends the process: 0 when `failure` is none.
    fn selftest_end(&mut self, mut run: Run, failure: Option<String>) {
        let (ml, mt, mb) = chrome::margins(self.ui.maximized);
        let (w, h) = (self.w as usize + 2 * ml, self.h as usize + mt + mb);
        if let Some(fb) = self.plat.framebuffer(w, h) {
            let lit = fb.iter().filter(|&&p| p != 0).count();
            let _ = writeln!(run.log, "frame: {w}x{h}, {lit} of {} pixels drawn", fb.len());
            let mut raw = Vec::with_capacity(8 + fb.len() * 4);
            raw.extend((w as u32).to_le_bytes());
            raw.extend((h as u32).to_le_bytes());
            raw.extend(fb.iter().flat_map(|p| p.to_le_bytes()));
            let _ = std::fs::write(run.dir.join("frame.argb"), raw);
        }
        let ok = failure.is_none();
        match failure {
            Some(f) => {
                let _ = writeln!(run.log, "FAILED: {f}\n--- the pane's text ---\n{}", self.selftest_text());
            }
            None => {}
        }
        let _ = writeln!(run.log, "RESULT: {}", if ok { "ok" } else { "FAILED" });
        let _ = std::fs::create_dir_all(&run.dir);
        let _ = std::fs::write(run.dir.join("selftest.txt"), &run.log);
        std::process::exit(if ok { 0 } else { 1 });
    }
}
