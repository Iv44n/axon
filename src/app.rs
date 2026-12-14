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
mod windows_overview;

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

mod groups_ui;
mod hosts_ui;
mod keep;
mod selftest;

const STALL: Duration = Duration::from_millis(250);
const CONTEXT_EVERY: Duration = Duration::from_millis(500);
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;
const DOUBLE_CLICK_MS: u32 = 400;
const MULTI_CLICK_MS: u32 = 350;
const WHEEL_LINES: f32 = 3.0;

const KS_ESCAPE: u32 = 0xff1b;
const KS_PAGE_UP: u32 = 0xff55;
const KS_PAGE_DOWN: u32 = 0xff56;
const KS_HOME: u32 = 0xff50;
const KS_END: u32 = 0xff57;
const KS_KP_ADD: u32 = 0xffab;
const KS_KP_SUBTRACT: u32 = 0xffad;
const KS_KP_0: u32 = 0xffb0;
const KS_LEFT: u32 = 0xff51;
const KS_UP: u32 = 0xff52;
const KS_RIGHT: u32 = 0xff53;
const KS_DOWN: u32 = 0xff54;

fn cursor_for(hit: Hit) -> u32 {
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

fn side_box(soft: &Soft) -> Option<(i32, i32, i32, i32)> {
    let (x0, y0, x1, y1) = soft.side_rect()?;
    let (ox, oy) = soft.origin();
    Some((x0 as i32 - ox as i32, y0 as i32 - oy as i32, (x1 - x0) as i32, (y1 - y0) as i32))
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

fn pane_status(p: &Pane) -> window_list::Status {
    if running(p) {
        window_list::Status::Running
    } else if let Some(a) = p.history.agent() {
        window_list::Status::Agent(a, p.agent_state)
    } else if p.history.remote().is_some() {
        window_list::Status::Remote
    } else if p.history.failed() {
        window_list::Status::Failed
    } else {
        window_list::Status::Idle
    }
}

fn pane_label(out: &mut String, i: usize, p: &Pane) {
    use std::fmt::Write;
    let _ = write!(out, "{} {}", tr(Str::Pane), i + 1);
    if own_title(&p.title) {
        let _ = write!(out, " \u{b7} {}", p.title);
    }
}

fn report_focus(p: &Pane, on: bool) {
    if p.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
        p.pty.notify(if on { &b"\x1b[I"[..] } else { &b"\x1b[O"[..] });
    }
}

fn tabs_span(w: u32) -> (i32, i32) {
    (chrome::TABS_X0 as i32, w as i32 - chrome::TABS_FROM_RIGHT as i32)
}

fn docks(w: &config::WindowsCfg, prefs_w: u32, ww: u32) -> (Dock, Dock) {
    let right = w.tabs == config::TabsPos::Right;
    let side = if w.side && w.tabs != config::TabsPos::Top { fit_side(ww, w.side_w, prefs_w) } else { 0 };
    (Dock { w: side, left: !right }, Dock { w: prefs_w, left: right })
}

const TAB_SCROLL_PX: f32 = 40.0;

const MIN_GRID: u32 = 120;

fn fit_side(ww: u32, side: u32, prefs_w: u32) -> u32 {
    if side + prefs_w + MIN_GRID <= ww { side } else { 0 }
}

fn fill_items(items: &mut window_list::Items, wins: &[Win], cur: usize, top: bool, edit: Editing) {
    items.clear();
    for (i, w) in wins.iter().enumerate() {
        let title = if edit.is_some_and(|(wi, _)| wi == i) { "" } else { win_title(w) };
        let badge = if top && w.panes.len() > 1 { w.panes.len() } else { 0 };
        items.push_win(title, i == cur, w.unread, badge, window_list::Status::of(w.panes.iter().map(pane_status)));
        if w.panes.len() > 1 {
            for (j, p) in w.panes.iter().enumerate() {
                items.push_pane(i == cur && j == w.focus, pane_status(p), |t| pane_label(t, j, p));
            }
        }
    }
}

fn group_items(groups: &[Group], wins: &[Win]) -> Vec<GroupItem> {
    groups
        .iter()
        .enumerate()
        .map(|(g, x)| {
            let members = || wins.iter().filter(move |w| w.group == Some(g));
            GroupItem {
                id: x.id,
                name: x.name.clone(),
                color: x.color,
                collapsed: x.collapsed,
                count: members().map(|w| w.panes.len()).sum(),
                busy: x.collapsed && members().any(|w| w.panes.iter().any(running)),
                label_w: 0,
            }
        })
        .collect()
}

type Editing<'a> = Option<(usize, &'a field::Field)>;

fn edit_of(f: &field::Field) -> window_list::Edit<'_> {
    window_list::Edit { text: f.text(), caret: f.caret(), sel: f.selection() }
}

#[allow(clippy::too_many_arguments)]
fn paint_side(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], right: bool, look: window_list::Look, edit: Editing, scratch: &mut Vec<u8>) {
    let (Some(rect), Some(b)) = (soft.side_rect(), side_box(soft)) else { return };
    soft.clear_rect(fb, rect);
    window_list::paint(soft, fb, b, !right, tr(Str::Windows), entries, groups, items, look, scratch);
    if let Some((wi, f)) = edit {
        window_list::paint_rename(soft, fb, window_list::Layout::Side { x0: b.0, y0: b.1, w: b.2, entries }, wi, &edit_of(f), look.hover, scratch);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_tabs(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], (w, first): (u32, usize), look: window_list::Look, edit: Editing, scratch: &mut Vec<u8>) {
    let (ox, oy) = soft.origin();
    let (x0, x1) = tabs_span(w);
    soft.clear_rect(fb, (ox + x0 as usize, oy, ox + x1 as usize, oy + chrome::TITLE_H));
    window_list::paint_top(soft, fb, (x0, x1), first, entries, groups, items, look, scratch);
    if let Some((wi, f)) = edit {
        window_list::paint_rename(soft, fb, window_list::Layout::Top { x0, x1, entries, groups, first }, wi, &edit_of(f), look.hover, scratch);
    }
}

fn spin_side(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], look: window_list::Look) {
    let Some(b) = side_box(soft) else { return };
    window_list::paint_spin(soft, fb, window_list::Layout::Side { x0: b.0, y0: b.1, w: b.2, entries }, b.1 + b.3, entries, groups, items, look);
}

fn spin_tabs(soft: &Soft, fb: &mut [u32], items: &window_list::Items, groups: &[GroupItem], entries: &[window_list::Entry], (w, first): (u32, usize), look: window_list::Look) {
    let (x0, x1) = tabs_span(w);
    let lay = window_list::Layout::Top { x0, x1, entries, groups, first };
    window_list::paint_spin(soft, fb, lay, 0, entries, groups, items, look);
}

fn give_back_to_overlays<'a>(overlays: &Stack, extent: &mut overlay::Extent, soft: &mut Soft, panes: impl Iterator<Item = &'a mut Pane>, geo: Geo) {
    let now = overlays.extent(geo);
    let was = std::mem::replace(extent, now);
    let part = match was.to_restore(now) {
        None => return,
        Some(overlay::Extent::Part(b)) => b,
        Some(_) => return soft.invalidate(),
    };
    let r = panes::Rect::new(part.0, part.1, part.2, part.3);
    if !soft.restore(r) {
        return soft.invalidate();
    }
    for (pi, pane) in panes.enumerate() {
        for row in soft.rows_under(pi, r.y, r.y2()) {
            pane.view.invalidate_row(row);
        }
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

    fn draw(&mut self) {
        if !self.dirty {
            self.waiting = None;
            return;
        }
        if self.plat.frame_pending() {
            self.waiting.get_or_insert_with(Instant::now);
            return;
        }
        let (ml, mt, mb) = geom::margins(self.ui.maximized);
        let (w, h) = (self.w as usize + 2 * ml, self.h as usize + mt + mb);
        let geo = self.geo();
        let chips_on = self.chips_on();
        let (drag, spinning) = (self.dnd_view(), self.spinning());
        let sh = self.shown();
        let (n, focus) = (sh.n, sh.focus);
        let ws = self.soft.workspace(self.w, self.h);
        self.slots.clear();
        self.slots.extend((0..n).map(|i| Slot { rect: sh.rect(i, ws), focus: i == focus, framed: n > 1 }));
        self.soft.set_layout(&self.slots);
        let handle = self.edge_drag.map(|d| (d.edge, true)).or(self.edge_hover.map(|e| (e, false)));
        self.soft.set_handle(handle.and_then(|(e, drags)| Some((panes::edge_line(sh.kind, n, ws, &sh.tracks, e)?, drags))));
        let cross = if n > 1 { self.pane_hover.filter(|&i| i < n) } else { None };
        for i in [self.close_shown, cross].into_iter().flatten().filter(|&i| i < n) {
            for r in self.soft.close_rows(i) {
                let (wi, pj) = sh.locate(i);
                self.wins[wi].panes[pj].view.invalidate_row(r);
            }
        }
        if self.overlays.has(overview::TAG) {
            self.sync_overview();
        }
        let Some(fb) = self.plat.framebuffer(w, h) else {
            self.waiting.get_or_insert_with(Instant::now);
            return;
        };
        self.waiting = None;
        let win = &self.wins[self.cur];
        let branch = if chips_on { win.pane().ctx.get(Chip::Branch) } else { "" };
        let shell = session::shell_path();
        let shell = shell.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()).unwrap_or("shell");
        let shell = shell.strip_suffix(".exe").unwrap_or(shell);
        let (cols, rows) = win.pane().size;
        self.soft.set_status(shell, branch, cols, rows);
        self.soft.set_ui(self.ui);
        let run = sh.run();
        give_back_to_overlays(&self.overlays, &mut self.overlay_extent, &mut self.soft, self.wins[run.clone()].iter_mut().flat_map(|w| w.panes.iter_mut()), geo);
        let chips = &self.cfg.input.chips;
        for (i, pane) in self.wins[run].iter_mut().flat_map(|w| w.panes.iter_mut()).enumerate() {
            pane.proxy.pending.store(false, Ordering::Release);
            self.soft.select(i);
            self.soft.set_dim(if i == focus { 255 } else { UNFOCUSED });
            let mut t = pane.term.lock();
            let hover = self.grid_hover.filter(|&(p, _)| p == i).map(|(_, r)| r);
            pane.chips.frame(chips_on, pane.ctx_dirty, &pane.history, &mut t, &mut pane.view, &mut self.soft, fb, (w, h), self.ui.focused && i == focus, hover);
            drop(t);
            pane.chips.paint(&pane.history, chips, &pane.view, &mut self.soft, fb, (w, h));
            pane.ctx_dirty = false;
        }
        self.soft.set_dim(255);
        self.soft.select(0);
        if let Some(i) = self.close_shown.filter(|&i| i < n && Some(i) != cross) {
            self.soft.clear_pane_close(fb, i);
        }
        if let Some(i) = cross {
            self.soft.paint_pane_close(fb, i, self.close_hot);
        }
        self.close_shown = cross;
        let top = self.cfg.windows.tabs == config::TabsPos::Top;
        let full = self.soft.last_full || self.side_dirty || (self.soft.title_painted && top) || drag.is_some();
        if full || self.spin_due {
            let look = window_list::Look { hover: self.side_hover, drag, phase: window_list::spin_phase(self.spin_t0.elapsed().as_millis()) };
            let edit: Editing = self.rename.as_ref().and_then(|r| self.wins.iter().position(|w| w.id == r.win).map(|wi| (wi, &r.field)));
            fill_items(&mut self.items, &self.wins, self.cur, top, edit);
            if !full {
                if top {
                    spin_tabs(&self.soft, fb, &self.items, &self.gitems, &self.entries, (self.w, self.strip_first), look);
                } else {
                    spin_side(&self.soft, fb, &self.items, &self.gitems, &self.entries, look);
                }
            } else if top {
                paint_tabs(&self.soft, fb, &self.items, &self.gitems, &self.entries, (self.w, self.strip_first), look, edit, &mut self.side_scratch);
            } else {
                let right = self.cfg.windows.tabs == config::TabsPos::Right;
                paint_side(&self.soft, fb, &self.items, &self.gitems, &self.entries, right, look, edit, &mut self.side_scratch);
            }
            self.side_dirty = false;
            self.spin_due = false;
            self.spin_at = spinning.then(|| Instant::now() + Duration::from_millis(window_list::SPIN_EVERY_MS));
        }
        let mut animating = false;
        if let (Some(p), Some(rect)) = (self.panel.as_mut(), self.soft.prefs_rect()) {
            let was = p.animating();
            animating = p.step(Instant::now());
            if self.soft.last_full || self.prefs_dirty || was || animating {
                self.soft.clear_rect(fb, rect);
                p.draw(fb, w, h, (ml, mt));
            }
        }
        if let (Some(p), Some(b), Some(rect)) = (self.hosts.as_mut(), self.book.as_ref(), self.soft.prefs_rect()) {
            let was = p.animating();
            animating |= p.step(Instant::now());
            if self.soft.last_full || self.prefs_dirty || was || animating {
                self.soft.clear_rect(fb, rect);
                p.draw(fb, w, h, (ml, mt), &b.hosts);
            }
        }
        self.prefs_dirty = false;
        let mut grid = AppGrid { soft: &self.soft, wins: &self.wins, scratch: &mut self.side_scratch };
        animating |= self.overlays.draw_with(fb, (w, h), (ml, mt), geo, Instant::now(), &mut grid);
        self.plat.present();
        self.dirty = animating;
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

    fn side_box(&self) -> Option<(i32, i32, i32, i32)> {
        side_box(&self.soft)
    }

    fn tabs_on_top(&self) -> bool {
        self.cfg.windows.tabs == config::TabsPos::Top
    }

    fn list_layout(&self) -> Option<(window_list::Layout<'_>, (i32, i32, i32, i32))> {
        if self.tabs_on_top() {
            let (x0, x1) = tabs_span(self.w);
            let lay = window_list::Layout::Top { x0, x1, entries: &self.entries, groups: &self.gitems, first: self.strip_first };
            return Some((lay, (x0, 0, x1 - x0, chrome::TITLE_H as i32 - 1)));
        }
        let (bx, by, bw, bh) = self.side_box()?;
        Some((window_list::Layout::Side { x0: bx, y0: by, w: bw, entries: &self.entries }, (bx, by, bw, bh)))
    }

    fn side_part_at(&self, x: f32, y: f32) -> Option<window_list::Part> {
        let (lay, (bx, by, bw, bh)) = self.list_layout()?;
        if x < bx as f32 || x >= (bx + bw) as f32 || y < by as f32 || y >= (by + bh) as f32 {
            return None;
        }
        lay.hit(x, y)
    }

    fn set_tabs(&mut self, pos: config::TabsPos) {
        let mut windows = self.cfg.windows.clone();
        windows.tabs = pos;
        if pos != config::TabsPos::Top {
            windows.side = true;
        }
        let msg = match pos {
            config::TabsPos::Left => Str::ToastPanelLeft,
            config::TabsPos::Right => Str::ToastPanelRight,
            config::TabsPos::Top => Str::ToastTabsTop,
        };
        let saved = config::save(&[("windows.tabs", Some(format!("{:?}", pos.name()))), ("windows.side", Some(windows.side.to_string()))]);
        self.cfg.windows = windows;
        self.relist();
        if let Some(p) = self.panel.as_mut() {
            p.follow_tabs(&self.cfg.windows);
            self.prefs_dirty = true;
        }
        self.relayout();
        match saved {
            Ok(_) => self.overlays.toast(tr(msg), None, 0, Instant::now()),
            Err(e) => self.overlays.toast(&format!("{}{e}", tr(Str::NotSaved)), None, 0, Instant::now()),
        }
    }

    fn toggle_side(&mut self) {
        if self.tabs_on_top() {
            self.toast(tr(Str::ToastNoPanel));
            return;
        }
        self.cfg.windows.side = !self.cfg.windows.side;
        self.side_hover = None;
        if let Some(p) = self.panel.as_mut() {
            p.follow_windows(&self.cfg.windows);
            self.prefs_dirty = true;
        }
        self.relayout();
    }

    fn new_win(&mut self) {
        self.close_overview();
        self.spawn_win(groups_ui::Spawn { activate: true, ..groups_ui::Spawn::default() });
    }

    fn close_win(&mut self, i: usize) {
        if i >= self.wins.len() {
            return;
        }
        if self.wins.len() == 1 {
            self.quit = true;
            return;
        }
        let was = self.wins[self.cur].id;
        let of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let cur = groups::after_close_in(&of, self.cur, &[i]);
        self.wins.remove(i);
        self.cur = cur;
        self.prune_groups();
        self.rebuild_side();
        self.show_after_close(was);
    }

    fn show_after_close(&mut self, was: u64) {
        if self.wins[self.cur].id != was {
            self.switch_to(self.cur);
        }
    }

    fn split(&mut self, dir: panes::Dir) {
        let (n, kind, focus, mut tracks) = match self.wins[self.cur].group {
            Some(_) => {
                let sh = self.shown();
                (sh.n, sh.kind, sh.focus, sh.tracks)
            }
            None => (1, panes::Kind::Single, 0, panes::Tracks::EVEN),
        };
        let next = panes::after_split(kind, n, dir);
        match (kind, next) {
            (panes::Kind::Cols, panes::Kind::Cols) => tracks.split(panes::Axis::Cols, n, focus),
            (panes::Kind::Rows, panes::Kind::Rows) => tracks.split(panes::Axis::Rows, n, focus),
            _ => {}
        }
        let ws = self.soft.workspace(self.w, self.h);
        let (min_w, min_h) = self.soft.min_pane(panes::MIN_COLS, panes::MIN_ROWS);
        if !panes::fits(next, n + 1, ws, &tracks, min_w, min_h) {
            if !panes::fits(next, n + 1, ws, &panes::Tracks::EVEN, min_w, min_h) {
                self.toast(tr(Str::ToastNoRoom));
                return;
            }
            tracks = panes::Tracks::EVEN;
        }
        let g = self.wins[self.cur].group.unwrap_or_else(|| self.group_around(self.cur));
        (self.groups[g].kind, self.groups[g].tracks) = (next, tracks);
        self.groups[g].collapsed = false;
        let o = groups_ui::Spawn { group: Some(g), after: Some(self.wins[self.cur].id), activate: true, ..groups_ui::Spawn::default() };
        self.spawn_win(o);
    }

    fn set_focus(&mut self, pi: usize) {
        let sh = self.shown();
        if sh.grouped {
            if pi < sh.n && pi != sh.focus {
                self.switch_to(sh.first + pi);
            }
            return;
        }
        let (cur, reporting) = (self.cur, self.ui.focused);
        let w = &mut self.wins[cur];
        if pi >= w.panes.len() || pi == w.focus {
            return;
        }
        if reporting {
            report_focus(&w.panes[w.focus], false);
            report_focus(&w.panes[pi], true);
        }
        w.focus = pi;
        self.titled(cur);
    }

    fn cycle_pane(&mut self, d: i32) {
        let sh = self.shown();
        if sh.n > 1 {
            self.set_focus(panes::cycle(sh.focus, sh.n, d));
        }
    }

    fn close_pane_asked(&mut self, wi: usize, pi: usize) {
        match self.wins.get(wi) {
            Some(w) if w.panes.len() == 1 && pi == 0 => self.close_wins(&[w.id], None),
            _ => self.close_pane(wi, pi),
        }
    }

    fn close_pane(&mut self, wi: usize, pi: usize) {
        let Some(w) = self.wins.get_mut(wi) else { return };
        if pi >= w.panes.len() {
            return;
        }
        if w.panes.len() == 1 {
            return self.close_win(wi);
        }
        let kept = (w.focus != pi).then(|| if w.focus > pi { w.focus - 1 } else { w.focus });
        w.panes.remove(pi);
        w.kind = panes::after_remove(w.kind, w.panes.len());
        w.focus = kept.unwrap_or_else(|| panes::focus_after_remove(pi));
        if self.ui.focused && wi == self.cur && kept.is_none() {
            report_focus(&w.panes[w.focus], true);
        }
        (self.pane_hover, self.grid_hover) = (None, None);
        if wi == self.cur {
            (self.selecting, self.held, self.cross_down) = (false, None, None);
        }
        self.relayout();
        self.rebuild_side();
        self.titled(wi);
    }

    fn shown_for(&self, wi: usize) -> Shown {
        let w = &self.wins[wi];
        let Some(g) = w.group else {
            return Shown { first: wi, grouped: false, kind: w.kind, n: w.panes.len(), focus: w.focus, group: None, tracks: panes::Tracks::EVEN };
        };
        let (first, n) = groups::span(self.wins.iter().map(|w| w.group), g).unwrap_or((wi, 1));
        let (kind, tracks) = self.groups.get(g).map_or((panes::Kind::Single, panes::Tracks::EVEN), |g| (g.kind, g.tracks));
        Shown { first, grouped: true, kind: panes::fit_kind(kind, n), n, focus: wi.saturating_sub(first).min(n - 1), group: Some(g), tracks }
    }

    fn shown(&self) -> Shown {
        self.shown_for(self.cur)
    }

    fn pane(&self, i: usize) -> &Pane {
        let (wi, pj) = self.shown().locate(i);
        &self.wins[wi].panes[pj]
    }

    fn pane_mut(&mut self, i: usize) -> &mut Pane {
        let (wi, pj) = self.shown().locate(i);
        &mut self.wins[wi].panes[pj]
    }

    fn shown_panes(&self) -> impl Iterator<Item = &Pane> {
        self.wins[self.shown().run()].iter().flat_map(|w| w.panes.iter())
    }

    fn shown_panes_mut(&mut self) -> impl Iterator<Item = &mut Pane> {
        let run = self.shown().run();
        self.wins[run].iter_mut().flat_map(|w| w.panes.iter_mut())
    }

    fn pane_under(&self, x: f32, y: f32) -> Option<usize> {
        let sh = self.shown();
        if sh.n == 1 {
            return Some(0);
        }
        panes::at(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, x, y)
    }

    fn pane_box(&self, pi: usize) -> (panes::Rect, bool) {
        let sh = self.shown();
        (sh.rect(pi, self.soft.workspace(self.w, self.h)), sh.n > 1)
    }

    fn edge_under(&self, x: f32, y: f32) -> Option<panes::Edge> {
        let sh = self.shown();
        sh.group?;
        panes::edge_at(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, x, y)
    }

    fn split_on_screen(&self) -> bool {
        let sh = self.shown();
        sh.group.is_some() && sh.n > 1
    }

    fn min_track(&self, a: panes::Axis) -> i32 {
        let (w, h) = self.soft.min_pane(panes::MIN_COLS, panes::MIN_ROWS);
        if a == panes::Axis::Cols { w } else { h }
    }

    fn split_resized(&mut self) {
        self.resize_panes(false);
        self.dirty = true;
        self.note_session();
    }

    fn edge_press(&mut self, e: panes::Edge, time: u32) {
        let sh = self.shown();
        let Some(g) = sh.group else { return };
        if self.edge_click != 0 && time.wrapping_sub(self.edge_click) < DOUBLE_CLICK_MS {
            self.edge_click = 0;
            if self.groups[g].tracks.n[e.axis as usize] != 0 {
                self.groups[g].tracks.even(e.axis);
                self.split_resized();
            }
            return;
        }
        self.edge_click = time;
        let Some(start) = panes::edge_pos(sh.kind, sh.n, self.soft.workspace(self.w, self.h), &sh.tracks, e) else { return };
        let at = if e.axis == panes::Axis::Cols { self.mouse.0 } else { self.mouse.1 };
        self.edge_drag = Some(EdgeDrag { edge: e, group: self.groups[g].id, grip: at - start as f32 });
        self.dirty = true;
    }

    fn edge_move(&mut self, x: f32, y: f32) {
        let Some(d) = self.edge_drag else { return };
        let sh = self.shown();
        let Some(g) = sh.group.filter(|&g| self.groups[g].id == d.group) else {
            self.edge_drag = None;
            self.dirty = true;
            return;
        };
        let at = if d.edge.axis == panes::Axis::Cols { x } else { y };
        let (ws, min) = (self.soft.workspace(self.w, self.h), self.min_track(d.edge.axis));
        if panes::drag(&mut self.groups[g].tracks, sh.kind, sh.n, ws, d.edge, (at - d.grip).round() as i32, min) {
            self.split_resized();
        }
    }

    fn grow_pane(&mut self, a: panes::Axis, dir: i32) {
        let sh = self.shown();
        let Some(g) = sh.group else { return };
        let (ws, min) = (self.soft.workspace(self.w, self.h), self.min_track(a));
        if panes::grow(&mut self.groups[g].tracks, sh.kind, sh.n, sh.focus, ws, a, dir, min) {
            self.split_resized();
        }
    }

    fn even_panes(&mut self) {
        if let Some(g) = self.shown().group
            && self.groups[g].tracks.uneven()
        {
            self.groups[g].tracks = panes::Tracks::EVEN;
            self.split_resized();
        }
    }

    fn rebuild_side(&mut self) {
        let id = self.wins[self.cur].id;
        self.wins.sort_by_key(|w| w.group.unwrap_or(usize::MAX));
        self.cur = self.wins.iter().position(|w| w.id == id).unwrap_or(0);
        self.resize_panes(false);
        let seen = self.shown().run();
        for w in &mut self.wins[seen] {
            w.unread = false;
        }
        self.dnd_cancel();
        self.relist();
        if self.hosts.is_some() {
            self.hosts_refresh();
        }
    }

    fn relist(&mut self) {
        self.note_session();
        let of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let folded: Vec<bool> = self.groups.iter().map(|g| g.collapsed).collect();
        let panes: Vec<usize> = self.wins.iter().map(|w| w.panes.len()).collect();
        self.entries = if self.tabs_on_top() { window_list::top_entries(&of, &folded, self.cur) } else { window_list::entries(&of, &folded, &panes, Some(self.cur)) };
        self.refresh_groups();
        self.reveal_active();
        self.side_hover = None;
        self.side_dirty = true;
        self.dirty = true;
    }

    fn reveal_active(&mut self) {
        let cur = self.cur;
        let Some(k) = self.entries.iter().position(|e| matches!(e, window_list::Entry::Row { win, .. } if *win == cur)) else { return };
        let first = match self.list_layout() {
            Some((lay @ window_list::Layout::Top { .. }, _)) => lay.reveal(k),
            _ => return,
        };
        if first != self.strip_first {
            self.strip_first = first;
            self.side_dirty = true;
            self.dirty = true;
        }
    }

    fn scroll_tabs(&mut self, pixels: f32, clicks: i32) -> bool {
        let (x, y) = self.mouse;
        let over = match self.list_layout() {
            Some((window_list::Layout::Top { .. }, (bx, by, bw, bh))) => x >= bx as f32 && x < (bx + bw) as f32 && y >= by as f32 && y < (by + bh) as f32,
            _ => false,
        };
        if !over {
            return false;
        }
        self.strip_acc += pixels;
        let by = if clicks != 0 { clicks } else { (self.strip_acc / TAB_SCROLL_PX).trunc() as i32 };
        self.strip_acc -= by as f32 * TAB_SCROLL_PX;
        let first = self.list_layout().map_or(self.strip_first, |(lay, _)| lay.scroll(by));
        if first != self.strip_first {
            self.strip_first = first;
            self.side_hover = None;
            self.side_dirty = true;
            self.dirty = true;
        }
        true
    }

    fn refresh_groups(&mut self) {
        self.gitems = group_items(&self.groups, &self.wins);
        window_list::measure(&mut self.gitems, &self.soft);
    }

    fn prune_groups(&mut self) {
        let mut of: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        groups::prune(&mut self.groups, &mut of);
        for (w, g) in self.wins.iter_mut().zip(of) {
            w.group = g;
        }
    }

    fn new_group(&mut self) {
        self.groups_made += 1;
        let color = groups::next_color(&self.groups.iter().map(|g| g.color).collect::<Vec<_>>());
        self.groups.push(Group { id: self.groups_made as u32, name: format!("{} {}", tr(Str::GroupName), self.groups_made), color, collapsed: false, kind: panes::Kind::Single, tracks: panes::Tracks::EVEN });
        self.wins[self.cur].group = Some(self.groups.len() - 1);
        self.prune_groups();
        self.rebuild_side();
    }

    fn ungroup(&mut self) {
        self.move_to_group(self.cur, None);
    }

    fn fold(&mut self, g: usize) {
        if let Some(group) = self.groups.get_mut(g) {
            group.collapsed = !group.collapsed;
            self.rebuild_side();
        }
    }

    fn switch_to(&mut self, i: usize) {
        let i = i.min(self.wins.len() - 1);
        (self.selecting, self.held, self.repeat, self.cross_down) = (false, None, None, None);
        let was = self.cur;
        if self.ui.focused && i != was && self.wins[i].group.is_some() && self.wins[i].group == self.wins[was].group {
            report_focus(self.wins[was].pane(), false);
            report_focus(self.wins[i].pane(), true);
        }
        self.cur = i;
        self.note_session();
        if i != was {
            let unfolded = self.wins[i].group.is_some_and(|g| std::mem::take(&mut self.groups[g].collapsed));
            if unfolded || self.groups.iter().any(|g| g.collapsed) {
                self.relist();
            }
        }
        (self.pane_hover, self.grid_hover) = (None, None);
        self.reveal_active();
        let run = self.shown().run();
        for w in &mut self.wins[run] {
            w.unread = false;
            for p in &mut w.panes {
                p.ctx_dirty = true;
                p.refresh.due = Some(Instant::now());
                p.read_dir();
            }
        }
        self.titled(i);
        self.soft.invalidate();
        self.side_dirty = true;
        self.dirty = true;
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

    fn chips_on(&self) -> bool {
        self.cfg.input.inline && !self.cfg.input.chips.is_empty()
    }

    fn sync_flag(&self) {
        let on = self.chips_on();
        for f in self.wins.iter().flat_map(|w| &w.panes).filter_map(|p| p.flag.as_ref()) {
            if on {
                let _ = std::fs::write(f, b"");
            } else {
                let _ = std::fs::remove_file(f);
            }
        }
    }

    fn context_due(&mut self, pi: usize, now: Instant) {
        if !self.chips_on() {
            return;
        }
        let r = &mut self.pane_mut(pi).refresh;
        let at = now.max(r.last + CONTEXT_EVERY);
        r.due = Some(r.due.map_or(at, |d| d.min(at)));
    }

    fn tick_context(&mut self) {
        for pi in 0..self.shown().n {
            self.tick_pane_context(pi);
        }
    }

    fn tick_pane_context(&mut self, pi: usize) {
        let (cur, pj) = self.shown().locate(pi);
        let pane = &mut self.wins[cur].panes[pj];
        let done = pane.refresh.done.lock().unwrap().take();
        if let Some(c) = done
            && c != pane.ctx
        {
            let moved = c.cwd != pane.ctx.cwd;
            pane.ctx = c;
            pane.history.set_ctx(&pane.ctx);
            pane.ctx_dirty = true;
            self.dirty = true;
            if moved {
                pane.read_dir();
                self.titled(cur);
            }
        }
        if !self.chips_on() {
            let r = &mut self.wins[cur].panes[pj].refresh;
            (r.due, r.clock_at) = (None, None);
            return;
        }
        let now = Instant::now();
        let r = &self.wins[cur].panes[pj].refresh;
        if r.clock_at.is_none_or(|t| now >= t) && self.cfg.input.chips.contains(&Chip::Time) {
            if r.clock_at.is_some() {
                self.context_due(pi, now);
            }
            self.wins[cur].panes[pj].refresh.clock_at = Some(now + crate::os::time::until_next_minute());
        }
        let pane = &mut self.wins[cur].panes[pj];
        if pane.refresh.due.is_some_and(|d| now >= d) {
            if pane.refresh.running.swap(true, Ordering::AcqRel) {
                pane.refresh.due = Some(now + Duration::from_millis(200));
                return;
            }
            pane.refresh.due = None;
            pane.refresh.last = now;
            let probe = Probe { pid: pane.shell, cwd: pane.cwd.clone(), report: pane.report.clone(), clock24: self.cfg.input.clock24 };
            let (done, running, proxy) = (pane.refresh.done.clone(), pane.refresh.running.clone(), pane.proxy.clone());
            let spawned = std::thread::Builder::new().name("context".into()).spawn(move || {
                let c = context::gather(&probe);
                *done.lock().unwrap() = Some(c);
                running.store(false, Ordering::Release);
                proxy.wake();
            });
            if spawned.is_err() {
                pane.refresh.running.store(false, Ordering::Release);
            }
        }
    }

    const SAVE_DELAY: Duration = Duration::from_millis(300);

    fn make_settings(&self) -> Settings {
        Settings::open(&self.shown_font, self.opacity)
            .with_input(&self.cfg.input)
            .with_windows(&self.cfg.windows)
            .with_blur(self.cfg.blur, self.plat.blur_supported())
            .with_lang(self.cfg.lang)
    }

    fn toggle_settings(&mut self) {
        if self.panel.is_some() {
            self.close_settings();
            return;
        }
        if self.hosts.is_some() {
            self.close_hosts();
        }
        let mut s = self.make_settings();
        s.start_faded();
        self.panel = Some(Box::new(s));
        self.ui.prefs = true;
        self.repeat = None;
        self.relayout();
    }

    fn open_settings(&mut self) {
        match self.panel.as_mut() {
            None => self.toggle_settings(),
            Some(p) => {
                p.focus = true;
                self.prefs_dirty = true;
                self.dirty = true;
            }
        }
    }

    fn close_settings(&mut self) {
        self.flush_save();
        if self.panel.take().is_none() {
            return;
        }
        self.ui.prefs = false;
        if self.hover == Hit::Prefs {
            self.hover = Hit::Client;
        }
        self.relayout();
    }

    fn apply(&mut self, d: &settings::Draft) {
        self.opacity = d.opacity;
        if self.cfg.lang != d.lang {
            self.cfg.lang = d.lang;
            i18n::set(d.lang.resolve_here());
        }
        if self.cfg.blur != d.blur {
            self.cfg.blur = d.blur;
            self.set_blur();
        }
        if self.cfg.windows != d.windows {
            self.cfg.windows = d.windows.clone();
            self.relist();
        }
        if d.font != self.shown_font {
            self.base_px = d.font.size;
            self.soft.update_fonts(&d.font);
            self.shown_font = d.font.clone();
            (self.cw, self.ch) = self.soft.cell();
        }
        self.soft.set_opacity(d.opacity);
        self.set_input(&d.input);
        self.relayout();
    }

    fn set_input(&mut self, input: &config::InputCfg) {
        if *input == self.cfg.input {
            return;
        }
        let clock_changed = input.clock24 != self.cfg.input.clock24;
        if input.cursor != self.cfg.input.cursor {
            for p in self.wins.iter().flat_map(|w| &w.panes) {
                session::set_cursor(&p.term, input.cursor);
            }
        }
        self.cfg.input = input.clone();
        let on = self.chips_on();
        for p in self.shown_panes_mut() {
            p.refresh.clock_at = None;
            if on {
                p.refresh.due = Some(Instant::now());
                if clock_changed {
                    p.ctx = Context::default();
                    p.history.set_ctx(&p.ctx);
                }
            }
            p.ctx_dirty = true;
        }
        self.sync_flag();
    }

    fn panel_effect(&mut self, e: Effect) {
        if e == Effect::None {
            return;
        }
        self.prefs_dirty = true;
        self.dirty = true;
        match e {
            Effect::None | Effect::Redraw => {}
            Effect::Apply => {
                let Some(d) = self.panel.as_ref().map(|p| p.draft.clone()) else { return };
                self.apply(&d);
                let settled = self.panel.as_ref().is_some_and(|p| p.settled());
                self.save_at = settled.then(|| Instant::now() + Self::SAVE_DELAY);
            }
            Effect::Settled => self.save_at = Some(Instant::now()),
            Effect::Close => {
                self.repeat = None;
                self.close_settings();
            }
        }
    }

    fn tick_save(&mut self) {
        if self.save_at.is_none_or(|t| Instant::now() < t) {
            return;
        }
        if self.panel.as_ref().is_some_and(|p| !p.settled()) {
            self.save_at = None;
            return;
        }
        self.flush_save();
    }

    fn flush_save(&mut self) {
        self.save_at = None;
        let Some(p) = self.panel.as_mut() else { return };
        let d = p.commit().clone();
        let changes = p.changes();
        if changes.is_empty() {
            return;
        }
        self.apply(&d);
        let Some(p) = self.panel.as_mut() else { return };
        match config::save(&changes) {
            Ok(_) => {
                p.saved();
                self.cfg.font = d.font.clone();
                self.cfg.opacity = Some(d.opacity);
                self.cfg_px = d.font.size;
            }
            Err(e) => {
                p.notice = Some(format!("{}{e}", tr(Str::NotSaved)));
                self.prefs_dirty = true;
                self.dirty = true;
            }
        }
    }

    fn prefs_box(&self) -> Option<(i32, i32, i32, i32)> {
        if self.panel.is_none() && self.hosts.is_none() {
            return None;
        }
        self.soft.prefs_box((self.w, self.h))
    }

    fn in_prefs(&self, x: f32, y: f32) -> bool {
        self.prefs_box().is_some_and(|(bx, by, bw, bh)| x >= bx as f32 && x < (bx + bw) as f32 && y >= by as f32 && y < (by + bh) as f32)
    }

    fn prefs_cursor(&self) -> u32 {
        match self.panel.as_ref().map(|p| p.hover) {
            Some(settings::Hit::Value(_)) => cursor::TEXT,
            Some(settings::Hit::Panel | settings::Hit::Outside | settings::Hit::Row(_)) | None => cursor::DEFAULT,
            Some(_) => cursor::POINTER,
        }
    }

    fn panel_button(&mut self, pressed: bool) -> bool {
        let over = self.in_prefs(self.mouse.0, self.mouse.1);
        let Some(p) = self.panel.as_mut() else { return false };
        if !pressed {
            let e = p.release();
            self.panel_effect(e);
            return false;
        }
        if !over {
            if p.focus {
                p.focus = false;
                self.prefs_dirty = true;
                self.dirty = true;
            }
            return false;
        }
        let e = p.press(self.mouse.0, self.mouse.1);
        self.prefs_dirty = true;
        self.panel_effect(e);
        true
    }

    fn reload(&mut self) -> bool {
        let cfg = config::load();
        i18n::set(cfg.lang.resolve_here());
        for p in self.wins.iter().flat_map(|w| &w.panes) {
            session::set_cursor(&p.term, cfg.input.cursor);
        }
        self.cfg = cfg.clone();
        self.relist();
        self.ui.status = cfg.status_bar;
        self.soft.set_ui(self.ui);
        self.set_blur();
        self.opacity = cfg.opacity.unwrap_or(chrome::OPACITY);
        self.base_px = cfg.font.size;
        self.cfg_px = cfg.font.size;
        self.soft.set_fonts(&cfg.font);
        self.shown_font = cfg.font.clone();
        self.soft.set_opacity(cfg.opacity.unwrap_or(chrome::OPACITY));
        (self.cw, self.ch) = self.soft.cell();
        for p in self.wins.iter_mut().flat_map(|w| &mut w.panes) {
            p.refresh.clock_at = None;
        }
        if self.chips_on() {
            for p in self.shown_panes_mut() {
                p.refresh.due = Some(Instant::now());
            }
        }
        self.sync_flag();
        if self.panel.is_some() {
            let mut s = self.make_settings();
            if let Some(old) = self.panel.as_ref() {
                (s.page, s.focus) = (old.page, old.focus);
            }
            self.panel = Some(Box::new(s));
            self.save_at = None;
        }
        self.relayout();
        true
    }

    fn zoom(&mut self, px: f32) -> bool {
        self.base_px = px.clamp(8.0, 48.0);
        self.shown_font.size = self.base_px;
        self.soft.set_font_px(self.base_px);
        (self.cw, self.ch) = self.soft.cell();
        self.relayout();
        true
    }

    fn mods(&self) -> Mods {
        #[cfg(target_os = "linux")]
        return self.xkb.as_ref().map(|x| x.mods()).unwrap_or_default();
        #[cfg(windows)]
        return crate::platform::win32::mods();
    }

    #[cfg(target_os = "linux")]
    fn on_key(&mut self, code: u32, pressed: bool) {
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

    fn tick_repeat(&mut self) {
        let now = Instant::now();
        let Some(r) = self.repeat.as_mut().filter(|r| now >= r.at) else { return };
        r.at = now + Duration::from_secs_f64(1.0 / self.rate.max(1) as f64);
        let key = r.key.clone();
        self.handle_key(&key);
    }

    fn handle_key(&mut self, k: &Key) -> bool {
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

    fn geo(&self) -> Geo {
        Geo { w: self.w as i32, h: self.h as i32, square: self.ui.maximized }
    }

    fn grab_input(&mut self) {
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

    fn open_overlay(&mut self, tag: u32, o: Box<dyn Overlay>) {
        self.grab_input();
        self.overlays.open(tag, o);
        self.dirty = true;
    }

    fn demo_overlay(&mut self, kind: &str) -> bool {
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

    fn overlay_reply(&mut self, r: Reply) {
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

    fn overlay_ran(&mut self, ran: Ran) {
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

    fn open_palette(&mut self) {
        let wins: Vec<catalog::WinInfo> = self.wins.iter().map(|w| catalog::WinInfo { id: w.id, title: win_title(w).to_string(), place: win_place(w).to_string(), group: w.group }).collect();
        let groups = group_items(&self.groups, &self.wins);
        let sh = self.shown();
        let split = if self.split_on_screen() { panes::dims(sh.kind, sh.n) } else { (1, 1) };
        let hosts = self.host_infos();
        let state = catalog::State { wins: &wins, hosts: &hosts, groups: &groups, cur: self.cur, panes: sh.n, split, overview: true };
        let list = catalog::build(&state);
        self.open_overlay(catalog::TAG, Box::new(Picker::new(list)));
    }

    fn run_cmd(&mut self, cmd: Cmd) {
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

    fn type_into_shell(&mut self, bytes: &'static [u8]) {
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

    fn overlay_button(&mut self, button: u8, pressed: bool, time: u32) -> bool {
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

    fn overlay_owns(&self, x: f32, y: f32) -> bool {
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

    fn panel_key(&mut self, k: &Key) -> bool {
        let Some(p) = self.panel.as_mut() else { return false };
        let e = p.key(k);
        self.panel_effect(e);
        self.panel.is_some()
    }

    fn paste(&mut self) -> bool {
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

    fn copy(&mut self) -> bool {
        let text = self.wins[self.cur].pane().term.lock().selection_to_string();
        if let Some(t) = text {
            self.plat.set_clipboard(&t);
        }
        true
    }

    fn drag_pane(&self) -> usize {
        self.drag.min(self.shown().n - 1)
    }

    fn viewport_cell(&self, pi: usize) -> (usize, usize, Side) {
        let cw = self.cw as f32;
        let (rect, framed) = self.pane_box(pi);
        let g = self.soft.grid(rect, framed);
        let (cols, rows) = self.pane(pi).size;
        let fx = ((self.mouse.0 - g.x as f32) / cw).max(0.0);
        let col = (fx as usize).min(cols - 1);
        let row = self.soft.row_at(pi, self.mouse.1).min(rows - 1);
        (col, row, if fx.fract() < 0.5 { Side::Left } else { Side::Right })
    }

    fn row_line(&self, pi: usize, row: usize) -> i32 {
        let fold = self.pane(pi).view.fold();
        if fold.rows == 0 {
            let off = self.pane(pi).term.lock().grid().display_offset();
            return row as i32 - off as i32;
        }
        fold.line(row).unwrap_or(fold.floor)
    }

    fn cell_at(&self, pi: usize) -> (Point, Side) {
        let (col, row, side) = self.viewport_cell(pi);
        (Point::new(Line(self.row_line(pi, row)), Column(col)), side)
    }

    fn reporting(&self, pi: usize) -> bool {
        let shift = self.mods().shift;
        !shift && mouse::reporting(*self.pane(pi).term.lock().mode())
    }

    fn report(&mut self, pi: usize, ev: mouse::Event) -> bool {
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

    fn report_button(&mut self, b: u8, pressed: bool) -> bool {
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

    fn on_pointer_move(&mut self, x: f32, y: f32) {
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

    fn on_button(&mut self, pressed: bool, time: u32) {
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

    fn click_caret(&mut self, pi: usize, p: Point) {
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

    fn on_scroll(&mut self, pixels: f32, clicks: i32) {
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

impl App {
    fn dnd_press(&mut self, part: window_list::Part, time: u32) {
        let grab = match part {
            window_list::Part::Row(w) => dnd::Grab::Win(w),
            window_list::Part::Head(g) => dnd::Grab::Group(g),
            _ => return,
        };
        let Some(r) = self.list_layout().and_then(|(lay, _)| lay.grab_box(grab)) else { return };
        let (x, y) = self.mouse;
        self.dnd = Some(Dnd { grab, time, press: (x, y), off: (x - r.0 as f32, y - r.1 as f32), size: (r.2, r.3), live: false, target: None, at: (x, y) });
    }

    fn dnd_move(&mut self, x: f32, y: f32) -> bool {
        let Some(d) = self.dnd.as_ref() else { return false };
        if !d.live && !dnd::started(d.press, (x, y)) {
            return false;
        }
        let grab = d.grab;
        let target = self.list_layout().filter(|(_, (bx, by, bw, bh))| x >= *bx as f32 && x < (bx + bw) as f32 && y >= *by as f32 && y < (by + bh) as f32).and_then(|(lay, _)| lay.target(grab, x, y));
        let Some(d) = self.dnd.as_mut() else { return false };
        let changed = !d.live || d.target != target || d.at != (x, y);
        (d.live, d.at, d.target) = (true, (x, y), target);
        self.plat.set_cursor(cursor::GRABBING);
        if changed {
            self.side_hover = None;
            self.side_dirty = true;
            self.dirty = true;
        }
        true
    }

    fn dnd_release(&mut self) -> bool {
        let Some(d) = self.dnd.take() else { return false };
        self.side_dirty = true;
        self.dirty = true;
        if !d.live {
            match d.grab {
                dnd::Grab::Win(w) => {
                    let id = self.wins[w].id;
                    let double = self.row_click.is_some_and(|(r, t)| r == id && d.time.wrapping_sub(t) < MULTI_CLICK_MS);
                    self.row_click = if double { None } else { Some((id, d.time)) };
                    self.go_to(w);
                    if double {
                        self.start_rename(w);
                    }
                }
                dnd::Grab::Group(g) => {
                    let id = self.groups[g].id;
                    let double = self.head_click.is_some_and(|(h, t)| h == id && d.time.wrapping_sub(t) < MULTI_CLICK_MS);
                    self.head_click = if double { None } else { Some((id, d.time)) };
                    self.fold(g);
                    if double {
                        self.open_group_dialog(Some(id), Vec::new());
                    }
                }
            }
            return true;
        }
        self.plat.set_cursor(cursor::POINTER);
        if let Some(to) = d.target {
            self.drop_on(d.grab, to);
        }
        true
    }

    fn dnd_cancel(&mut self) {
        if let Some(d) = self.dnd.take()
            && d.live
        {
            self.plat.set_cursor(cursor::DEFAULT);
            self.side_dirty = true;
            self.dirty = true;
        }
    }

    fn dnd_view(&self) -> Option<window_list::Dragging> {
        let d = self.dnd.as_ref().filter(|d| d.live)?;
        let (lay, region) = self.list_layout()?;
        let region = if self.tabs_on_top() {
            let r = lay.grab_box(d.grab)?;
            (region.0, r.1, region.2, r.3)
        } else {
            region
        };
        Some(window_list::Dragging { grab: d.grab, target: d.target, at: window_list::ghost_at(region, d.size, d.at, d.off) })
    }

    fn drop_on(&mut self, grab: dnd::Grab, to: dnd::Target) {
        let before: Vec<Option<usize>> = self.wins.iter().map(|w| w.group).collect();
        let Some(a) = dnd::arrange(&before, self.groups.len(), grab, to) else { return };
        let id = self.wins[self.cur].id;
        let moved = if let dnd::Grab::Win(w) = grab { Some((win_title(&self.wins[w]).to_string(), before[w].map(|g| self.groups[g].name.clone()))) } else { None };
        let mut wins: Vec<Option<Win>> = self.wins.drain(..).map(Some).collect();
        self.wins = a.order.iter().filter_map(|&i| wins.get_mut(i)?.take()).collect();
        let mut groups: Vec<Option<Group>> = self.groups.drain(..).map(Some).collect();
        self.groups = a.groups.iter().filter_map(|&g| groups.get_mut(g)?.take()).collect();
        for (w, g) in self.wins.iter_mut().zip(&a.group) {
            w.group = *g;
        }
        if let Some(g) = a.unfold {
            self.groups[g].collapsed = false;
        }
        self.cur = self.wins.iter().position(|w| w.id == id).unwrap_or(0);
        self.rebuild_side();
        if let (Some((title, was)), dnd::Grab::Win(w)) = (moved, grab) {
            let now = a.order.iter().position(|&i| i == w).and_then(|at| a.group[at]).map(|g| self.groups[g].name.clone());
            if was != now {
                let msg = match now {
                    Some(g) => groups::fill(tr(Str::ToastMoved), &[&title, &g]),
                    None => groups::fill(tr(Str::ToastUngrouped), &[&title]),
                };
                self.overlays.toast(&msg, None, 0, Instant::now());
            }
        }
    }

    fn spinning(&self) -> bool {
        (self.tabs_on_top() || self.soft.side_rect().is_some()) && self.wins.iter().any(|w| w.panes.iter().any(running))
    }

    fn tick_spin(&mut self) {
        if self.spin_at.is_some_and(|t| Instant::now() >= t) {
            self.spin_at = None;
            self.spin_due = true;
            self.dirty = true;
        }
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
