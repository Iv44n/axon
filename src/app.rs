use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use alacritty_terminal::{
    Term,
    event::{Event as TermEvent, EventListener, Notify, WindowSize},
    event_loop::Notifier,
    grid::Scroll,
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::TermMode,
};

use crate::{
    base::agent, chips::bar, term::caret,
    workspace::window_list,
    chips::history::{self, History, Hook},
    base::i18n::{self, Str, tr},
    base::cell::pack,
    render::chrome::{self, Hit, Ui},
    base::geom::{self, EDGE_BOTTOM, EDGE_LEFT, EDGE_RIGHT, EDGE_TOP},
    commands::catalog::{self, Cmd},
    config::{self, Chip, Config, FontCfg},
    chips::context::{self, Context, Probe},
    workspace::ctxmenu, workspace::dnd, ui::field, workspace::group_dialog,
    workspace::groups::{self, Group, GroupItem},
    term::input, term::mouse,
    ui::overlay::{self, Click, Geo, Overlay, Ran, Reply, Stack},
    render::paint::Paint,
    debug::overlay_demo, workspace::overview, base::palette, base::panes, commands::picker::Picker, term::session,
    hosts::panel::Hosts,
    settings::{self, Effect, Settings},
    term::shell, hosts::ssh,
    render::soft::{Dock, Slot, Soft, UNFOCUSED},
    term::view::View,
    platform::{Event, Key, Mods, Plat, Wake, cursor},
};
#[cfg(target_os = "linux")]
use crate::platform::xkb::Xkb;
use windows_overview::AppGrid;

mod chips_ui;
mod dnd_ui;
mod draw;
mod groups_ui;
mod hosts_ui;
mod keep;
mod keys;
mod list_ui;
mod overlays;
mod panes_ui;
mod pointer;
mod selftest;
mod settings_ui;
mod windows_overview;

use list_ui::*;
use pointer::*;

const STALL: Duration = Duration::from_millis(250);
const CONTEXT_EVERY: Duration = Duration::from_millis(500);
#[derive(Clone)]
struct Proxy {
    wake: Arc<Wake>,
    pending: Arc<AtomicBool>,
    queue: Arc<Mutex<VecDeque<TermEvent>>>,
    hooks: Arc<Mutex<VecDeque<(Instant, Hook)>>>,
}

impl Proxy {
    fn wake(&self) {
        self.wake.signal();
    }
}

impl EventListener for Proxy {
    fn send_event(&self, e: TermEvent) {
        match e {
            TermEvent::Wakeup => {
                if !self.pending.swap(true, Ordering::AcqRel) {
                    self.wake();
                }
            }
            TermEvent::Title(t) if history::parse(&t).is_some() => {
                if let Some(h) = history::parse(&t) {
                    self.hooks.lock().unwrap().push_back((Instant::now(), h));
                    self.wake();
                }
            }
            e => {
                self.queue.lock().unwrap().push_back(e);
                self.wake();
            }
        }
    }
}

struct Refresh {
    due: Option<Instant>,
    last: Instant,
    running: Arc<AtomicBool>,
    done: Arc<Mutex<Option<Context>>>,
    clock_at: Option<Instant>,
}

struct PlatClip<'a>(&'a mut Plat);

impl overlay::Clipboard for PlatClip<'_> {
    fn get(&mut self) -> Option<String> {
        self.0.clipboard_text()
    }

    fn set(&mut self, text: &str) {
        self.0.set_clipboard(text);
    }
}

#[cfg_attr(windows, allow(dead_code))]
struct Repeat {
    code: u32,
    key: Key,
    at: Instant,
}

struct Pane {
    term: Arc<FairMutex<Term<Proxy>>>,
    pty: Notifier,
    proxy: Proxy,
    view: View,
    ctx: Context,
    history: History,
    ctx_dirty: bool,
    chips: bar::Chips,
    shell: u32,
    cwd: Option<PathBuf>,
    report: Option<PathBuf>,
    flag: Option<PathBuf>,
    refresh: Refresh,
    title: String,
    agent_state: agent::State,
    dir: String,
    place: PathBuf,
    size: (usize, usize),
}

struct Win {
    panes: Vec<Pane>,
    focus: usize,
    kind: panes::Kind,
    unread: bool,
    id: u64,
    group: Option<usize>,
    name: String,
}

impl Win {
    fn pane(&self) -> &Pane {
        &self.panes[self.focus]
    }
}

#[derive(Clone, Copy)]
struct Shown {
    first: usize,
    grouped: bool,
    kind: panes::Kind,
    n: usize,
    focus: usize,
    group: Option<usize>,
    tracks: panes::Tracks,
}

impl Shown {
    fn run(self) -> std::ops::Range<usize> {
        self.first..self.first + if self.grouped { self.n.max(1) } else { 1 }
    }

    fn rect(&self, i: usize, ws: panes::Rect) -> panes::Rect {
        panes::rect(self.kind, self.n, i, ws, &self.tracks)
    }

    fn locate(self, i: usize) -> (usize, usize) {
        if self.grouped { (self.first + i, 0) } else { (self.first, i) }
    }
}

struct Dnd {
    grab: dnd::Grab,
    time: u32,
    press: (f32, f32),
    off: (f32, f32),
    size: (i32, i32),
    live: bool,
    target: Option<dnd::Target>,
    at: (f32, f32),
}

#[derive(Clone, Copy)]
struct EdgeDrag {
    edge: panes::Edge,
    group: u32,
    grip: f32,
}

impl Drop for Pane {
    fn drop(&mut self) {
        for f in [&self.report, &self.flag].into_iter().flatten() {
            let _ = std::fs::remove_file(f);
        }
        let _ = self.pty.0.send(alacritty_terminal::event_loop::Msg::Shutdown);
    }
}

struct App {
    plat: Plat,
    soft: Soft,
    wins: Vec<Win>,
    cur: usize,
    wake: Arc<Wake>,
    next_win: u64,
    scope_ok: Option<bool>,
    side_hover: Option<window_list::Part>,
    side_dirty: bool,
    side_scratch: Vec<u8>,
    items: window_list::Items,
    groups: Vec<Group>,
    groups_made: usize,
    entries: Vec<window_list::Entry>,
    rename: Option<groups_ui::Rename>,
    undo: Option<groups_ui::Undo>,
    menu_for: Option<groups_ui::Target>,
    row_click: Option<(u64, u32)>,
    head_click: Option<(u32, u32)>,
    answer: group_dialog::Answer,
    gitems: Vec<GroupItem>,
    dnd: Option<Dnd>,
    spin_at: Option<Instant>,
    strip_first: usize,
    strip_acc: f32,
    spin_due: bool,
    spin_t0: Instant,
    #[cfg(target_os = "linux")]
    xkb: Option<Xkb>,
    press_repeats: bool,
    selftest: Option<selftest::Run>,
    ui: Ui,
    hover: Hit,
    w: u32,
    h: u32,
    cols: usize,
    rows: usize,
    cw: u32,
    ch: u32,
    slots: Vec<Slot>,
    pane_hover: Option<usize>,
    close_hot: bool,
    close_shown: Option<usize>,
    cross_down: Option<usize>,
    edge_hover: Option<panes::Edge>,
    edge_drag: Option<EdgeDrag>,
    edge_click: u32,
    drag: usize,
    base_px: f32,
    cfg_px: f32,
    shown_font: FontCfg,
    cfg: Config,
    opacity: f32,
    waiting: Option<Instant>,
    panel: Option<Box<Settings>>,
    hosts: Option<Box<Hosts>>,
    book: Option<ssh::Book>,
    host_undo: Option<(usize, ssh::Host)>,
    host_offer: Option<ssh::Form>,
    hosts_clicks: overlay::Clicks,
    overlays: Stack,
    overlay_cursor: Option<overlay::Cursor>,
    prefs_dirty: bool,
    overlay_extent: overlay::Extent,
    save_at: Option<Instant>,
    dirty: bool,
    quit: bool,
    mouse: (f32, f32),
    grid_hover: Option<(usize, usize)>,
    selecting: bool,
    held: Option<u8>,
    reported: (usize, usize),
    scroll_acc: f32,
    title_click: u32,
    grid_click: (u32, u8),
    click: Option<(usize, Point)>,
    keep_session: bool,
    session_at: Option<Instant>,
    repeat: Option<Repeat>,
    rate: i32,
    delay: i32,
}

fn own_title(t: &str) -> bool {
    if t.is_empty() || t.split_once(':').is_some_and(|(host, _)| host.contains('@') && !host.contains(' ')) {
        return false;
    }
    let t = t.strip_prefix("Administrator: ").unwrap_or(t).to_ascii_lowercase();
    !(t.ends_with(".exe") || t == "windows powershell")
}

fn status_mark(t: &str) -> usize {
    let Some(c) = t.chars().next() else { return 0 };
    let rest = &t[c.len_utf8()..];
    let rest = rest.strip_prefix('\u{fe0f}').unwrap_or(rest);
    if c.is_ascii() || c.is_alphanumeric() || !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return 0;
    }
    t.len() - rest.trim_start().len()
}

fn dir_name(dir: &str) -> &str {
    match dir.rsplit(['/', '\\']).next() {
        Some("") | None => if dir.is_empty() || dir.starts_with('/') { "/" } else { dir },
        Some(name) => name,
    }
}

impl Pane {
    fn cwd_now(&self) -> Option<PathBuf> {
        self.cwd.clone().or_else(|| crate::os::proc::cwd(self.shell))
    }

    fn read_dir(&mut self) -> bool {
        let Some(cwd) = self.cwd_now() else { return false };
        let home = crate::os::paths::home();
        let dir = context::tidy_dir(&cwd.to_string_lossy(), home.as_deref().and_then(std::path::Path::to_str));
        let moved = dir != self.dir || cwd != self.place;
        (self.dir, self.place) = (dir, cwd);
        moved
    }
}

fn pane_name(p: &Pane) -> &str {
    if own_title(&p.title) { &p.title } else { p.history.command().unwrap_or_else(|| dir_name(&p.dir)) }
}

fn win_place(w: &Win) -> &str {
    &w.pane().dir
}

fn auto_title(w: &Win) -> &str {
    let p = w.pane();
    if own_title(&p.title) || p.history.command().is_some() {
        return pane_name(p);
    }
    w.panes.iter().find_map(|q| q.history.command()).unwrap_or_else(|| pane_name(p))
}

fn win_title(w: &Win) -> &str {
    if w.name.is_empty() { auto_title(w) } else { &w.name }
}

static ALL_RUNNING: AtomicBool = AtomicBool::new(false);

fn running(p: &Pane) -> bool {
    ALL_RUNNING.load(Ordering::Relaxed) || p.history.busy()
}

fn report_focus(p: &Pane, on: bool) {
    if p.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
        p.pty.notify(if on { &b"\x1b[I"[..] } else { &b"\x1b[O"[..] });
    }
}

pub fn run() -> bool {
    let app = match App::new() {
        Ok(app) => app,
        Err(e) => {
            eprintln!("axon: {e}; falling back to winit");
            return false;
        }
    };
    if let Err(e) = app.run() {
        eprintln!("axon: {e}");
        std::process::exit(1);
    }
    true
}

impl Pane {
    fn spawn(wake: &Arc<Wake>, n: u64, (cols, rows, cw, ch): (usize, usize, u32, u32), cursor: config::CursorKind, chips: bool, dir: Option<PathBuf>, scope: bool) -> Pane {
        let proxy = Proxy { wake: wake.clone(), pending: Arc::new(AtomicBool::new(false)), queue: Arc::default(), hooks: Arc::default() };
        let (report, flag) = (shell::report_path(std::process::id(), n), shell::flag_path(std::process::id(), n));
        let shell_path = session::shell_path();
        let inherited = std::env::var("PROMPT_COMMAND").ok();
        let env = shell::env_vars(&shell_path, report.as_deref(), flag.as_deref(), inherited.as_deref()).into_iter().collect();
        let (term, pty, shell) = session::spawn(proxy.clone(), cols, rows, cw, ch, n, env, cursor, dir, scope);
        let mut pane = Pane {
            term,
            pty,
            proxy,
            view: View::new(),
            ctx: Context::default(),
            history: History::default(),
            ctx_dirty: true,
            chips: bar::Chips::default(),
            shell,
            cwd: None,
            report,
            flag,
            refresh: Refresh { due: chips.then(Instant::now), last: Instant::now(), running: Arc::new(AtomicBool::new(false)), done: Arc::default(), clock_at: None },
            title: String::new(),
            agent_state: agent::State::Unknown,
            dir: String::new(),
            place: PathBuf::new(),
            size: (cols, rows),
        };
        pane.read_dir();
        pane
    }
}

impl Win {
    fn new(pane: Pane, id: u64) -> Win {
        Win { panes: vec![pane], focus: 0, kind: panes::Kind::Single, unread: false, id, group: None, name: String::new() }
    }
}

impl App {
    fn new() -> std::io::Result<App> {
        let cfg = config::load();
        let aids = config::aids::Aids::read();
        i18n::set(cfg.lang.resolve_here());
        let scope_probe = crate::os::scope::probe(cfg.windows.scope);
        let base_px = cfg.font.size;
        let shown_font = cfg.font.clone();
        let opacity = cfg.opacity.unwrap_or(chrome::OPACITY);
        let mut soft = Soft::new(&cfg.font, opacity);
        soft.cursor_color = pack(palette::CURSOR.r, palette::CURSOR.g, palette::CURSOR.b, 255);
        soft.set_title("axon", "");
        let (cw, ch) = soft.cell();

        let mut plat = Plat::connect("axon", "axon")?;
        #[cfg(target_os = "linux")]
        let mut xkb = Some(Xkb::load().ok_or_else(|| std::io::Error::other("libxkbcommon.so.0 not found, the keyboard would not work"))?);
        let (mut w, mut h) = (1000, 640);
        let mut ui = Ui { status: cfg.status_bar, ..Ui::IDLE };
        let (mut rate, mut delay) = (25, 600);
        'first: loop {
            plat.wait(None)?;
            plat.read_events()?;
            while let Some(ev) = plat.next_event() {
                match ev {
                    Event::Configure { w: nw, h: nh, square } => {
                        if nw > 0 && nh > 0 {
                            (w, h) = (nw as u32, nh as u32);
                        }
                        ui.maximized = square;
                        break 'first;
                    }
                    Event::Focus(f) => ui.focused = f,
                    Event::Close => std::process::exit(0),
                    #[cfg(target_os = "linux")]
                    Event::Keymap(text) => {
                        if let Some(x) = xkb.as_mut() {
                            x.set_keymap(&text);
                        }
                    }
                    Event::RepeatInfo { rate: r, delay: d } => (rate, delay) = (r, d),
                    _ => {}
                }
            }
        }

        let wake = Arc::new(Wake::new()?);
        let (side_dock, prefs_dock) = docks(&cfg.windows, 0, w);
        soft.set_docks(side_dock, prefs_dock);
        ui.side = match (cfg.windows.tabs, cfg.windows.side) {
            (config::TabsPos::Top, _) => 0,
            (_, true) => 2,
            (_, false) => 1,
        };
        soft.set_ui(ui);
        let lone = soft.grid(soft.workspace(w, h), false);
        let (cols, rows) = (lone.cols, lone.rows);
        if let Some(dir) = shell::report_path(std::process::id(), 0).as_deref().and_then(std::path::Path::parent) {
            shell::remove_stale_reports(dir);
        }
        let cfg_chips = cfg.input.inline && !cfg.input.chips.is_empty();
        let scope_ok = cfg.windows.scope.then(|| scope_probe.works());
        let plan = keep::plan(&cfg, aids.set);
        let first_dir = plan.saved.as_ref().and_then(|s| s.wins.first()).and_then(|w| keep::folder(&w.dir));
        let first = Win::new(Pane::spawn(&wake, 0, (cols, rows, cw, ch), cfg.input.cursor, cfg_chips, first_dir, scope_ok == Some(true)), 0);
        let mut app = App {
            plat,
            soft,
            wins: vec![first],
            cur: 0,
            wake,
            next_win: 1,
            scope_ok,
            side_hover: None,
            side_dirty: true,
            side_scratch: Vec::new(),
            items: window_list::Items::default(),
            groups: Vec::new(),
            groups_made: 0,
            entries: Vec::new(),
            rename: None,
            undo: None,
            menu_for: None,
            row_click: None,
            head_click: None,
            answer: group_dialog::Answer::default(),
            gitems: Vec::new(),
            dnd: None,
            spin_at: None,
            strip_first: 0,
            strip_acc: 0.0,
            spin_due: false,
            spin_t0: Instant::now(),
            #[cfg(target_os = "linux")]
            xkb,
            press_repeats: false,
            selftest: selftest::Run::new(aids.selftest.as_deref()),
            ui,
            hover: Hit::Client,
            w,
            h,
            cols,
            rows,
            cw,
            ch,
            slots: Vec::new(),
            pane_hover: None,
            close_hot: false,
            close_shown: None,
            cross_down: None,
            edge_hover: None,
            edge_drag: None,
            edge_click: 0,
            drag: 0,
            base_px,
            cfg_px: base_px,
            shown_font,
            cfg,
            opacity,
            panel: None,
            hosts: None,
            book: None,
            host_undo: None,
            host_offer: None,
            hosts_clicks: overlay::Clicks::default(),
            overlays: Stack::default(),
            overlay_cursor: None,
            prefs_dirty: false,
            overlay_extent: overlay::Extent::Nothing,
            save_at: None,
            dirty: true,
            waiting: None,
            quit: false,
            mouse: (0.0, 0.0),
            grid_hover: None,
            selecting: false,
            held: None,
            reported: (usize::MAX, 0),
            scroll_acc: 0.0,
            title_click: 0,
            grid_click: (0, 0),
            click: None,
            keep_session: plan.keep,
            session_at: None,
            repeat: None,
            rate,
            delay,
        };
        app.set_geometry();
        app.rebuild_side();
        app.sync_flag();
        if let Some(saved) = &plan.saved {
            app.restore_session(saved);
        }
        app.note_session();
        for _ in 1..aids.windows {
            app.new_win();
        }
        if aids.groups && app.wins.len() > 1 {
            app.new_group();
            app.wins[1].group = Some(0);
            app.rebuild_side();
        }
        if plan.saved.is_none() {
            app.switch_to(0);
        }
        for _ in 1..aids.panes {
            app.split(panes::Dir::Auto);
        }
        if aids.running {
            ALL_RUNNING.store(true, Ordering::Relaxed);
            app.refresh_groups();
        }
        if aids.settings {
            app.toggle_settings();
        }
        if aids.overview {
            app.toggle_overview();
        }
        if let Some(kind) = aids.hosts.as_deref()
            && !app.hosts_ui(kind)
        {
            eprintln!("axon: AXON_HOSTS is one of list, new, edit, import, export");
        }
        if let Some(kind) = aids.list_ui.as_deref()
            && !app.list_ui(kind)
        {
            eprintln!("axon: AXON_LIST_UI is one of dialog, edit, menu, group-menu, pane-menu, strip-menu, rename, close, toast (edit and group-menu need AXON_GROUPS=1)");
        }
        if let Some(kind) = aids.demo_overlay.as_deref()
            && !app.demo_overlay(kind)
        {
            eprintln!("axon: AXON_DEMO_OVERLAY is one of {}, palette", overlay_demo::KINDS.join(", "));
        }
        Ok(app)
    }

    fn run(mut self) -> std::io::Result<()> {
        while !self.quit {
            self.draw();
            self.plat.flush()?;

            let now = Instant::now();
            let timeout = [self.repeat.as_ref().map(|r| r.at), self.waiting.map(|t| t + STALL), self.save_at, self.session_at, self.overlays.deadline(now), self.undo.as_ref().map(|u| u.until), self.spin_at, self.selftest.as_ref().map(|t| t.next)]
                .into_iter()
                .chain(self.shown_panes().flat_map(|p| [p.refresh.due, p.refresh.clock_at]))
                .flatten()
                .min()
                .map(|at| at.saturating_duration_since(now));
            let wake = self.wake.clone();
            let (plat_ready, wake_ready) = self.plat.wait_wake(&wake, timeout)?;
            if wake_ready {
                wake.clear();
                self.dirty = true;
                let now = Instant::now();
                for pi in 0..self.shown().n {
                    if self.pane(pi).proxy.pending.load(Ordering::Acquire) {
                        self.context_due(pi, now);
                    }
                }
            }
            if plat_ready {
                self.plat.read_events()?;
            }
            self.term_events();
            while let Some(ev) = self.plat.next_event() {
                self.wl_event(ev);
            }
            self.tick_repeat();
            self.tick_context();
            match self.overlays.tick(Instant::now()) {
                overlay::Tick::Gone => {
                    self.soft.invalidate();
                    self.dirty = true;
                }
                overlay::Tick::Repaint => self.dirty = true,
                overlay::Tick::Rest => {}
            }
            self.tick_save();
            self.tick_session();
            self.tick_undo(Instant::now());
            self.tick_spin();
            self.tick_selftest();
            if self.waiting.is_some_and(|t| t.elapsed() >= STALL) {
                self.plat.give_up_waiting();
                self.waiting = None;
            }
        }
        self.flush_save();
        self.save_session();
        Ok(())
    }

    fn term_events(&mut self) {
        let mut gone = Vec::new();
        let seen = self.shown().run();
        for i in 0..self.wins.len() {
            for j in 0..self.wins[i].panes.len() {
                if !seen.contains(&i) && self.wins[i].panes[j].proxy.pending.swap(false, Ordering::AcqRel) {
                    if !self.wins[i].unread {
                        self.wins[i].panes[j].read_dir();
                        self.wins[i].unread = true;
                        self.side_dirty = true;
                        self.dirty = true;
                    }
                }
                loop {
                    let Some((at, hook)) = self.wins[i].panes[j].proxy.hooks.lock().unwrap().pop_front() else { break };
                    let p = &mut self.wins[i].panes[j];
                    let named = p.history.command().is_some();
                    let said = matches!(hook, Hook::Label(..));
                    let prompt = matches!(hook, Hook::Prompt { .. });
                    let mut session = None;
                    let moved = match hook {
                        Hook::Start => {
                            p.history.start(at);
                            false
                        }
                        Hook::Label(word, ssh) => {
                            p.history.set_label(&word);
                            session = ssh;
                            false
                        }
                        Hook::Prompt { n, status } => {
                            p.history.prompt(n, status, at, &p.ctx);
                            p.read_dir()
                        }
                        Hook::Dir(dir) => {
                            p.cwd = Some(PathBuf::from(dir));
                            p.read_dir()
                        }
                    };
                    if let Some(d) = session {
                        self.ssh_session(i, j, d);
                    } else if self.hosts.is_some() && prompt {
                        self.hosts_refresh();
                    }
                    self.refresh_groups();
                    if moved {
                        self.note_session();
                    }
                    if moved || said || named != self.wins[i].panes[j].history.command().is_some() {
                        self.titled(i);
                    }
                    self.side_dirty = true;
                    self.dirty = true;
                }
                loop {
                    let Some(e) = self.wins[i].panes[j].proxy.queue.lock().unwrap().pop_front() else { break };
                    match e {
                        TermEvent::Title(mut t) => {
                            let state = agent::State::of_title(&t);
                            t.drain(..status_mark(&t));
                            let pane = &mut self.wins[i].panes[j];
                            let new = pane.title != t || pane.agent_state != state;
                            (pane.title, pane.agent_state) = (t, state);
                            let moved = pane.read_dir();
                            if moved {
                                self.note_session();
                            }
                            if new || moved {
                                self.titled(i);
                            }
                        }
                        TermEvent::ResetTitle => {
                            self.wins[i].panes[j].title.clear();
                            self.wins[i].panes[j].agent_state = agent::State::Unknown;
                            if self.wins[i].panes[j].read_dir() {
                                self.note_session();
                            }
                            self.titled(i);
                        }
                        TermEvent::PtyWrite(t) => self.wins[i].panes[j].pty.notify(t.into_bytes()),
                        TermEvent::ClipboardStore(_, t) => self.plat.set_clipboard(&t),
                        TermEvent::ClipboardLoad(..) => {}
                        TermEvent::ColorRequest(c, f) => {
                            let p = &self.wins[i].panes[j];
                            let rgb = p.term.lock().colors()[c].unwrap_or_else(|| crate::term::color::by_index(c));
                            p.pty.notify(f(rgb).into_bytes());
                        }
                        TermEvent::TextAreaSizeRequest(f) => {
                            let p = &self.wins[i].panes[j];
                            let ws = WindowSize { num_lines: p.size.1 as u16, num_cols: p.size.0 as u16, cell_width: self.cw as u16, cell_height: self.ch as u16 };
                            p.pty.notify(f(ws).into_bytes());
                        }
                        TermEvent::Exit | TermEvent::ChildExit(_) => gone.push((i, j)),
                        _ => {}
                    }
                }
            }
        }
        gone.sort_unstable();
        gone.dedup();
        for (i, j) in gone.into_iter().rev() {
            self.close_pane(i, j);
        }
    }

    fn titled(&mut self, i: usize) {
        if i == self.cur {
            let (name, place) = (win_title(&self.wins[i]), win_place(&self.wins[i]));
            self.plat.set_title(&format!("{name} {place}"));
            self.soft.set_title(name, place);
        }
        self.side_dirty = true;
        self.dirty = true;
    }

    fn apply_inset(&mut self) {
        let prefs_w = if self.panel.is_some() || self.hosts.is_some() { Dock::panel_width(self.w) } else { 0 };
        let (side, prefs) = docks(&self.cfg.windows, prefs_w, self.w);
        self.soft.set_ui(self.ui);
        self.soft.set_docks(side, prefs);
        self.soft.set_tabs_top(self.cfg.windows.tabs == config::TabsPos::Top);
        if let (Some(p), Some(b)) = (self.panel.as_mut(), self.soft.prefs_box((self.w, self.h))) {
            p.place(b, prefs.left);
            self.prefs_dirty = true;
        }
        if let (Some(p), Some(bk), Some(b)) = (self.hosts.as_mut(), self.book.as_ref(), self.soft.prefs_box((self.w, self.h))) {
            p.place(b, prefs.left, self.w <= crate::hosts::panel::NARROW, &bk.hosts);
            self.prefs_dirty = true;
        }
        self.ui.side = match (self.cfg.windows.tabs, self.cfg.windows.side) {
            (config::TabsPos::Top, _) => 0,
            (_, true) => 2,
            (_, false) => 1,
        };
    }

    fn wl_event(&mut self, ev: Event) {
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

    fn set_geometry(&mut self) {
        let (ml, mt, _) = geom::margins(self.ui.maximized);
        let grab = if self.ui.maximized { None } else { Some(chrome::EDGE_OUT as i32) };
        self.plat.set_geometry(ml as i32, mt as i32, self.w as i32, self.h as i32, grab);
        self.set_blur();
    }

    fn set_blur(&mut self) {
        if !self.cfg.blur {
            return self.plat.set_blur(&[]);
        }
        let (ml, mt, _) = geom::margins(self.ui.maximized);
        let radius = if self.ui.maximized { 0 } else { chrome::RADIUS as i32 };
        let (rects, n) = chrome::blur_strips(ml as i32, mt as i32, self.w as i32, self.h as i32, radius);
        self.plat.set_blur(&rects[..n]);
    }

    fn relayout(&mut self) {
        self.apply_inset();
        let ws = self.soft.workspace(self.w, self.h);
        let lone = self.soft.grid(ws, false);
        (self.cols, self.rows) = (lone.cols, lone.rows);
        self.resize_panes(true);
        self.reveal_active();
        self.side_dirty = true;
        self.dirty = true;
    }

    fn resize_panes(&mut self, all: bool) {
        let ws = self.soft.workspace(self.w, self.h);
        for wi in 0..self.wins.len() {
            let sh = self.shown_for(wi);
            for pj in 0..self.wins[wi].panes.len() {
                let i = if sh.grouped { wi - sh.first } else { pj };
                let g = self.soft.grid(sh.rect(i, ws), sh.n > 1);
                let p = &mut self.wins[wi].panes[pj];
                let moved = p.size != (g.cols, g.rows);
                if moved {
                    p.size = (g.cols, g.rows);
                    session::resize(&p.term, &p.pty, g.cols, g.rows, self.cw, self.ch);
                }
                p.ctx_dirty |= all || moved;
            }
        }
    }

    fn scope_for_new(&mut self) -> bool {
        self.cfg.windows.scope && *self.scope_ok.get_or_insert_with(|| crate::os::scope::probe(true).works())
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use config::{TabsPos, WindowsCfg};

    #[test]
    fn a_shells_default_title_is_not_a_title_of_its_own() {
        for default in ["", "ana@pc: ~/code", "ana@pc:~", "C:\\Program Files\\PowerShell\\7\\pwsh.exe", "Administrator: C:\\Windows\\System32\\cmd.exe", "Windows PowerShell"] {
            assert!(!own_title(default), "{default:?}");
        }
        for own in ["vim main.rs", "htop", "Deploy: step 2", "build.exe is running"] {
            assert!(own_title(own), "{own:?}");
        }
    }

    #[test]
    fn a_programs_status_mark_is_cut_from_its_title() {
        let cut = |t: &'static str| &t[status_mark(t)..];
        for (t, rest) in [("✳ Fix the icons", "Fix the icons"), ("◐ Fix the icons", "Fix the icons"), ("◑ Claude Code", "Claude Code"), ("✦  Working", "Working"), ("⠂ build", "build"), ("✳\u{fe0f} notes", "notes"), ("✳", "")] {
            assert_eq!(cut(t), rest, "{t:?}");
        }
        for t in ["vim main.rs", "~ home", "* notes", "- list", "λ calc", "Ñandú", "1 · 2", "✳notes", "→", ""] {
            assert_eq!(cut(t), if t == "→" { "" } else { t }, "{t:?}");
        }
        assert!(!own_title(cut("✳")));
    }

    #[test]
    fn a_directorys_name_is_its_last_part_on_either_system() {
        for (dir, name) in [("~/lab/axon", "axon"), ("…/a/b/c", "c"), ("/", "/"), ("", "/"), ("~", "~"), ("~\\code\\axon", "axon"), ("C:\\Users\\Ana", "Ana"), ("C:\\", "C:\\")] {
            assert_eq!(dir_name(dir), name, "{dir:?}");
        }
    }

    #[test]
    fn the_settings_are_at_the_edge_opposite_the_windows_panel() {
        let cfg = |tabs, side| WindowsCfg { tabs, side, side_w: 240, ..WindowsCfg::default() };
        assert_eq!(docks(&cfg(TabsPos::Left, true), 372, 1000), (Dock { w: 240, left: true }, Dock { w: 372, left: false }));
        assert_eq!(docks(&cfg(TabsPos::Right, true), 372, 1000), (Dock { w: 240, left: false }, Dock { w: 372, left: true }));
        assert_eq!(docks(&cfg(TabsPos::Left, false), 372, 1000), (Dock { w: 0, left: true }, Dock { w: 372, left: false }));
        assert_eq!(docks(&cfg(TabsPos::Top, true), 372, 1000), (Dock { w: 0, left: true }, Dock { w: 372, left: false }));
        let (a, b) = docks(&cfg(TabsPos::Right, true), 0, 1000);
        assert_eq!((a.w, b.w), (240, 0));
        for tabs in TabsPos::ALL {
            let (a, b) = docks(&cfg(tabs, true), 372, 1000);
            assert!(a.w == 0 || a.left != b.left, "{tabs:?}");
        }
    }

    #[test]
    fn a_narrow_window_keeps_room_for_the_grid_by_hiding_the_windows_panel() {
        let cfg = WindowsCfg { tabs: TabsPos::Left, side: true, side_w: 220, ..WindowsCfg::default() };
        assert_eq!(docks(&cfg, 198, 1000).0.w, 220);
        let (side, prefs) = docks(&cfg, 198, 320);
        assert_eq!((side.w, prefs.w), (0, 198));
        for ww in 320..1200 {
            for prefs_w in [0, Dock::panel_width(ww)] {
                let (a, b) = docks(&cfg, prefs_w, ww);
                assert!(ww >= a.w + b.w + MIN_GRID, "{ww} {prefs_w}");
            }
        }
    }
}
