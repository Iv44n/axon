#![cfg(test)]

use crate::term::{Term, VoidListener, Column, Line, Point, Side, Selection, SelectionType, Config, Processor};

use crate::{
    base::agent::{Agent, State},
    chips::bar,
    render::chrome::{self, Ui},
    config::{Chip, FontCfg, Smoothing, TabsPos, WindowsCfg},
    base::geom,
    chips::context::Context,
    chips::history::History,
    base::i18n::{self, Lang},
    base::palette, base::panes, term::session,
    hosts::panel::{Btn, Fld, Focus, Hit as HostHit, Hosts, Tool},
    settings::{self, Settings},
    hosts::ssh,
    workspace::window_list::{self, Status},
    render::soft::{Dock, Slot, Soft, Target, UNFOCUSED},
    term::view::View,
};

mod group_scenes;
mod overlay_scenes;
mod overview_scenes;
mod png;
mod repaint;
use png::*;

const W: u32 = 900;
const H: u32 = 620;
const PX: f32 = 15.0;
const OPACITY: f32 = chrome::OPACITY;

const SHELL: &str = "\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~/lab/apps/axon\x1b[0m$ ls --color\r\n\
\x1b[1;34msrc\x1b[0m  \x1b[1;34mknowledge\x1b[0m  Cargo.toml  \x1b[32mscripts\x1b[0m  README.md  \x1b[31mbad.rs\x1b[0m\r\n\
\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~/lab/apps/axon\x1b[0m$ git diff --stat\r\n\
\x20src/chrome.rs | 120 \x1b[32m++++++++++\x1b[31m---\x1b[0m\r\n\
\x20src/soft.rs   |  42 \x1b[32m+++++\x1b[31m-\x1b[0m\r\n\
\x202 files changed, 141 insertions(+), 21 deletions(-)\r\n\
\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~/lab/apps/axon\x1b[0m$ cargo build --release\r\n\
\x1b[1;32m   Compiling\x1b[0m axon v0.1.0 (/home/user/lab/apps/axon)\r\n\
\x1b[1;32m    Finished\x1b[0m `release` profile [optimized] target(s) in 52.47s\r\n\
\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~/lab/apps/axon\x1b[0m$ ";

const COLORS: &str = "\x1b[1m normal \x1b[0m \x1b[30m██\x1b[31m██\x1b[32m██\x1b[33m██\x1b[34m██\x1b[35m██\x1b[36m██\x1b[37m██\x1b[0m  \
black red green yellow blue magenta cyan white\r\n\
\x1b[1m bright \x1b[0m \x1b[90m██\x1b[91m██\x1b[92m██\x1b[93m██\x1b[94m██\x1b[95m██\x1b[96m██\x1b[97m██\x1b[0m\r\n\
\r\n\
\x20\x1b[31merror\x1b[0m  \x1b[32mok\x1b[0m  \x1b[33mwarning\x1b[0m  \x1b[34minfo\x1b[0m  \x1b[35mtodo\x1b[0m  \x1b[36mhint\x1b[0m  \
\x1b[90mcomment\x1b[0m  \x1b[1mbold\x1b[0m  \x1b[2mdim\x1b[0m\r\n\
\x20\x1b[4munderline\x1b[0m  \x1b[9mstrike\x1b[0m  \x1b[7m inverse \x1b[0m  \x1b[41;97m bg red \x1b[0m \x1b[42;30m bg green \x1b[0m \
\x1b[44;97m bg blue \x1b[0m \x1b[100;97m bg gray \x1b[0m\r\n\
\r\n\
\x20┌─ box ─────────┐  █▓▒░  λ → ✓ ✗ • …\r\n\
\x20│ [\x1b[32m██████\x1b[90m░░░\x1b[0m]   │  64%  The quick brown fox jumps over the lazy dog\r\n\
\x20└───────────────┘  0O 1lI| {}[]() <= >= != == -> => :: 0x1f\r\n\
\r\n\
\x20selected text shows the selection colour\r\n\
\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~\x1b[0m$ ";

const DOLLAR: &str = "\x1b[1;38;2;255;180;84m$\x1b[0m";

fn with_hook(typed: &str) -> String {
    const PROMPT: &str = "\x1b[1;32muser@axon\x1b[0m:\x1b[1;34m~/lab/apps/axon\x1b[0m$ ";
    let mut out = String::new();
    for (n, part) in SHELL.split(PROMPT).enumerate() {
        if n > 0 {
            out.push_str(&format!("\x1b[8;38;2;0;0;{n}m \x1b[0m\r\n{DOLLAR}\x1b[8m \x1b[0m"));
        }
        out.push_str(part);
    }
    out + typed
}

fn pane_text(i: usize) -> String {
    let p = |n: u32| format!("\x1b[8;38;2;0;0;{n}m \x1b[0m\r\n{DOLLAR}\x1b[8m \x1b[0m");
    match i % 4 {
        0 => with_hook(""),
        1 => format!("{}ls\r\n\x1b[1;34msrc\x1b[0m  \x1b[1;34mknowledge\x1b[0m  Cargo.toml\r\n{}git status\r\nOn branch main\r\nnothing to commit, working tree clean\r\n{}", p(1), p(3), p(4)),
        2 => format!("{}cargo test\r\n\x1b[1;32m   Compiling\x1b[0m axon v0.1.0\r\ntest result: \x1b[32mok\x1b[0m. 211 passed\r\n{}\x1b[31mfailed\x1b[0m\r\n{}", p(1), p(2), p(4)),
        _ => format!("{}htop\r\n  PID USER   %CPU %MEM\r\n 4212 alice   3.1  0.9 axon\r\n{}", p(1), p(4)),
    }
}

fn pane_status(i: usize) -> Status {
    match i {
        1 => Status::Running,
        3 => Status::Failed,
        _ => Status::Idle,
    }
}

#[derive(Clone, Copy)]
struct PaneScene {
    n: usize,
    kind: panes::Kind,
    focus: usize,
    cross: Option<(usize, bool)>,
    resize: &'static [(panes::Axis, u8, u8, f32)],
    edge: Option<(panes::Axis, u8, u8, bool)>,
}

impl PaneScene {
    fn tracks(&self, ws: panes::Rect, soft: &Soft) -> panes::Tracks {
        let mut t = panes::Tracks::EVEN;
        let (min_w, min_h) = soft.min_pane(panes::MIN_COLS, panes::MIN_ROWS);
        for &(axis, node, k, share) in self.resize {
            let (o, len, min) = if axis == panes::Axis::Cols { (ws.x, ws.w, min_w) } else { (ws.y, ws.h, min_h) };
            panes::drag(&mut t, self.kind, self.n, ws, panes::Edge { axis, node, k }, o + (len as f32 * share) as i32, min);
        }
        t
    }
}

fn demo_history(ctx: &Context) -> History {
    let (mut h, t) = (History::default(), std::time::Instant::now());
    h.prompt(1, 0, t, ctx);
    h.start(t);
    h.prompt(2, 0, t + std::time::Duration::from_millis(12), ctx);
    h.start(t + std::time::Duration::from_millis(20));
    h.prompt(3, 127, t + std::time::Duration::from_millis(1520), ctx);
    h.start(t + std::time::Duration::from_millis(1600));
    h.prompt(4, 0, t + std::time::Duration::from_millis(54_070), ctx);
    h
}

struct Prefs {
    page: settings::Page,
    sel: usize,
    hover: settings::Hit,
    typing: &'static str,
    hold: Option<(Chip, (i32, i32))>,
    blur: (bool, bool),
    windows: WindowsCfg,
    scroll: i32,
    focus: bool,
    tabs: bool,
}

fn prefs(page: settings::Page, sel: usize, hover: settings::Hit) -> Option<Prefs> {
    Some(Prefs { page, sel, hover, typing: "", hold: None, blur: (false, true), windows: WindowsCfg::default(), scroll: 0, focus: true, tabs: false })
}

#[derive(Clone, Copy)]
enum Over {
    Win(usize, f32),
    Group(usize, f32),
    Blank,
}

#[derive(Clone, Copy)]
struct DragScene {
    grab: crate::workspace::dnd::Grab,
    over: Over,
}

#[derive(Clone, Copy)]
struct ListScene {
    grouped_tabs: bool,
    fold0: bool,
    status: [Status; 5],
    phase: f32,
    drag: Option<DragScene>,
    respin: Option<f32>,
    first: usize,
}

const NO_LIST: ListScene = ListScene { grouped_tabs: false, fold0: false, status: [Status::Idle; 5], phase: 0.125, drag: None, respin: None, first: 0 };

const BUSY: [Status; 5] = [Status::Idle, Status::Running, Status::Failed, Status::Idle, Status::Idle];

const AGENTS: [Status; 5] = [
    Status::Agent(Agent::Claude, State::Working),
    Status::Agent(Agent::Claude, State::Waiting),
    Status::Agent(Agent::Codex, State::Unknown),
    Status::Agent(Agent::Antigravity, State::Unknown),
    Status::Running,
];

struct Scene {
    name: &'static str,
    label: &'static str,
    group: &'static str,
    ui: Ui,
    opacity: f32,
    font: FontCfg,
    prefs: Option<Prefs>,
    title: &'static str,
    input: &'static str,
    lang: Lang,
    select: Option<(i32, usize)>,
    bar: Option<(Context, Vec<Chip>)>,
    side: Option<(crate::config::TabsPos, Option<crate::workspace::window_list::Part>)>,
    folded: bool,
    panes: Option<PaneScene>,
    edit: Option<(usize, &'static str, bool)>,
    list: ListScene,
    hover: Option<usize>,
    hosts: Option<HostsScene>,
}

#[derive(Clone, Copy)]
struct HostsScene {
    book: fn() -> Vec<ssh::Host>,
    setup: fn(&mut Hosts, &[ssh::Host]),
}

fn hs(setup: fn(&mut Hosts, &[ssh::Host])) -> Option<HostsScene> {
    Some(HostsScene { book: sample_hosts, setup })
}

fn sample_hosts() -> Vec<ssh::Host> {
    let mut h = ssh::sample();
    let now = ssh::now();
    h[0].last = now - 60;
    h[3].last = now - 3 * 3600;
    h[1].last = now - 30 * 3600;
    h
}

const REMOTE: [Status; 5] = [Status::Idle, Status::Running, Status::Idle, Status::Remote, Status::Idle];

fn sample_context() -> Context {
    let mut c = Context::default();
    for (chip, t) in [
        (Chip::Time, "03:48 pm"),
        (Chip::User, "alice"),
        (Chip::Env, "condaenv"),
        (Chip::Pyenv, "3.12.1"),
        (Chip::Host, "alice@axon"),
        (Chip::Dir, "~/lab/apps/axon"),
        (Chip::Branch, "feature/input-bar"),
        (Chip::Changes, "3 • +10 -2"),
        (Chip::Kube, "kube-context"),
    ] {
        c.text[chip as usize] = t.to_string();
    }
    c
}

const TITLE: &str = "arcton|~/lab/apps/arcton";

fn scenes() -> Vec<Scene> {
    let base = |name, label, group, ui| Scene {
        name,
        label,
        group,
        ui,
        opacity: OPACITY,
        font: FontCfg::sized(PX),
        prefs: None,
        title: TITLE,
        input: SHELL,
        select: None,
        bar: None,
        side: None,
        folded: false,
        panes: None,
        edit: None,
        list: NO_LIST,
        lang: Lang::En,
        hover: None,
        hosts: None,
    };
    let bar = |chips: &[Chip]| Some((sample_context(), chips.to_vec()));
    let chips3 = || bar(&[Chip::Time, Chip::Dir, Chip::Branch]);
    let split = |n, kind, focus, cross| Some(PaneScene { n, kind, focus, cross, resize: &[], edge: None });
    let resized = |n, kind, focus, resize, edge| Some(PaneScene { n, kind, focus, cross: None, resize, edge });
    use panes::Axis::{Cols, Rows};
    let side_ui = Ui { side: 2, ..Ui::IDLE };
    let hooked: &'static str = Box::leak(with_hook("").into_boxed_str());
    let typing: &'static str = Box::leak(with_hook("git commit -m \"wire the chips to the prompt\"").into_boxed_str());
    let bar_cursor: &'static str = Box::leak(format!("{SHELL}\x1b[6 q").into_boxed_str());
    let underline_cursor: &'static str = Box::leak(format!("{SHELL}\x1b[4 q").into_boxed_str());
    let font = |weight, letter_spacing, line_height| FontCfg { weight, letter_spacing, line_height, ..FontCfg::sized(PX) };
    let open = Ui { prefs: true, ..Ui::IDLE };
    let hosts_ui = Ui { hosts: true, side: 2, ..Ui::IDLE };
    use settings::{Hit, Page, Row};
    vec![
        base("rest", "Focused, at rest", "window", Ui::IDLE),
        base("hover", "Pointer over the buttons (close)", "states", Ui { hover: 1, ..Ui::IDLE }),
        base("pressed", "Maximize held down", "states", Ui { hover: 3, down: true, ..Ui::IDLE }),
        base("unfocused", "Unfocused", "states", Ui { focused: false, ..Ui::IDLE }),
        base("maximized", "Maximized or tiled (square, no shadow)", "states", Ui { maximized: true, ..Ui::IDLE }),
        Scene { title: "colores|~", input: COLORS, select: Some((10, 13)), ..base("colors", "Palette, attributes and selection", "colour", Ui::IDLE) },
        Scene { opacity: 0.80, ..base("opacity-80", "Opacity 0.80", "opacity", Ui::IDLE) },
        Scene { opacity: 0.88, ..base("opacity-88", "Opacity 0.88 (default)", "opacity", Ui::IDLE) },
        Scene { opacity: 0.94, ..base("opacity-94", "Opacity 0.94", "opacity", Ui::IDLE) },
        base("gear-hover", "Pointer over the settings gear", "states", Ui { hover: 4, ..Ui::IDLE }),
        Scene { prefs: prefs(Page::Font, 0, Hit::Panel).map(|p| Prefs { tabs: true, ..p }), font: FontCfg { family: Some("JetBrains Mono".into()), ..FontCfg::sized(PX) }, ..base("prefs", "Settings panel docked beside the grid: Font page, the keyboard on the active tab (as it opens)", "settings", open) },
        Scene { prefs: prefs(Page::Font, 0, Hit::Panel), ..base("prefs-row", "The keyboard on the first row", "settings", open) },
        Scene { prefs: prefs(Page::Font, 2, Hit::Slider(Row::Weight, 0.4)), ..base("prefs-slider", "Dragging the weight slider", "settings", open) },
        Scene { prefs: prefs(Page::Font, 4, Hit::Panel).map(|p| Prefs { typing: "-1.5", ..p }), ..base("prefs-typing", "Typing a number into a box", "settings", open) },
        Scene { prefs: prefs(Page::Font, 6, Hit::Defaults), font: font(500, 1.0, 1.0), opacity: 0.80, ..base("prefs-reset", "Pointer over the reset button, other values changed", "settings", open) },
        Scene { bar: bar(&Chip::ALL), input: hooked, ..base("chips", "Every chip: the longest are cut, then the last dropped", "prompt chips", Ui::IDLE) },
        Scene { bar: chips3(), input: hooked, hover: Some(2), ..base("chips-hover", "Pointer over a command's block: how it ended shows at the end of its line", "prompt chips", Ui::IDLE) },
        Scene { bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]), input: typing, ..base("chips-few", "Four chips, a command being typed", "prompt chips", Ui::IDLE) },
        Scene { bar: bar(&Chip::ALL), input: hooked, font: FontCfg::sized(20.0), ..base("chips-large", "At 20 px", "prompt chips", Ui::IDLE) },
        Scene { bar: bar(&[Chip::Dir, Chip::Branch]), input: typing, opacity: 0.80, ..base("chips-80", "Opacity 0.80", "prompt chips", Ui::IDLE) },
        Scene { ..base("chips-off", "Chips off: the prompt as the shell draws it", "prompt chips", Ui::IDLE) },
        Scene { input: bar_cursor, ..base("cursor-bar", "Cursor as a bar (DECSCUSR 6, or [input] cursor = \"bar\")", "window", Ui::IDLE) },
        Scene { input: underline_cursor, ..base("cursor-underline", "Cursor as an underline", "window", Ui::IDLE) },
        base("status-bar", "Status bar on ([window] status_bar = true; off by default)", "window", Ui { status: true, ..Ui::IDLE }),
        Scene { prefs: prefs(Page::Font, 7, Hit::Toggle(Row::Blur)).map(|p| Prefs { blur: (true, false), ..p }), opacity: 0.80, ..base("prefs-blur", "Blur on, but the compositor (GNOME) offers none", "settings", open) },
        Scene { prefs: prefs(Page::Input, 0, Hit::Tab(Page::Input)), ..base("prefs-input", "Input page, shell prompt: the clock and the chips are inert", "settings", open) },
        Scene {
            prefs: prefs(Page::Input, 3, Hit::Chip(Chip::Dir)),
            bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]),
            input: hooked,
            ..base("prefs-chips", "Input page, chips on: four chips, pointer over dir, the terminal beside it narrower", "settings", open)
        },
        Scene {
            prefs: prefs(Page::Input, 4, Hit::Panel).map(|p| Prefs { scroll: 999, ..p }),
            bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]),
            input: hooked,
            ..base("prefs-note", "Input page scrolled to its end: the note with its keycaps, the scrollbar", "settings", open)
        },
        Scene { prefs: prefs(Page::Windows, 0, Hit::Choice(Row::Tabs, 1)), ..base("prefs-windows", "Windows page: position, panel visible, width, the note", "settings", open) },
        Scene { prefs: prefs(Page::Font, 0, Hit::Close), ..base("prefs-close", "Pointer over the close cross", "settings", open) },
        Scene { prefs: prefs(Page::Font, 1, Hit::Panel).map(|p| Prefs { focus: false, ..p }), ..base("prefs-unfocused", "The keyboard is on the terminal: no row is lit", "settings", open) },
        Scene {
            prefs: prefs(Page::Windows, 0, Hit::Panel),
            side: Some((TabsPos::Left, None)),
            ..base("prefs-with-side", "Panel of windows at the left and the settings at the right: both beside one narrow grid", "settings", Ui { side: 2, ..open })
        },
        Scene {
            prefs: prefs(Page::Windows, 0, Hit::Choice(Row::Tabs, 0)).map(|p| Prefs { windows: WindowsCfg { tabs: TabsPos::Right, ..WindowsCfg::default() }, ..p }),
            side: Some((TabsPos::Right, None)),
            ..base("prefs-side-right", "Windows at the right: the settings go to the left, as the reference does", "settings", Ui { side: 2, ..open })
        },
        Scene {
            prefs: prefs(Page::Windows, 0, Hit::Panel).map(|p| Prefs { windows: WindowsCfg { tabs: TabsPos::Top, ..WindowsCfg::default() }, ..p }),
            side: Some((TabsPos::Top, None)),
            ..base("prefs-tabs-top", "Tabs at the top: the panel's rows (visible, width) are inert", "settings", Ui { side: 0, ..open })
        },
        Scene { lang: Lang::Es, prefs: prefs(Page::Font, 0, Hit::Panel), ..base("prefs-es", "Settings in Spanish: Font page", "language", open) },
        Scene {
            lang: Lang::Es,
            prefs: prefs(Page::Input, 3, Hit::Chip(Chip::Dir)),
            bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]),
            input: hooked,
            ..base("prefs-es-input", "Settings in Spanish: Input page", "language", open)
        },
        Scene { lang: Lang::Es, prefs: prefs(Page::Windows, 0, Hit::Panel), ..base("prefs-es-windows", "Settings in Spanish: Windows page", "language", open) },
        Scene { lang: Lang::Es, bar: bar(&Chip::ALL), input: hooked, ..base("chips-es", "Status bar hints in Spanish", "language", Ui::IDLE) },
        Scene { font: FontCfg { smoothing: Smoothing::Gray, ..FontCfg::sized(PX) }, ..base("text-gray", "Grey smoothing, hinted", "font", Ui::IDLE) },
        Scene { font: FontCfg { hinting: false, ..FontCfg::sized(PX) }, ..base("text-unhinted", "LCD smoothing, no hinting", "font", Ui::IDLE) },
        Scene { font: FontCfg { smoothing: Smoothing::Gray, hinting: false, ..FontCfg::sized(PX) }, ..base("text-plain", "Grey smoothing, no hinting (how it was)", "font", Ui::IDLE) },
        Scene {
            prefs: prefs(Page::Input, 3, Hit::Panel).map(|p| Prefs { hold: Some((Chip::Branch, (262, 262))), ..p }),
            bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]),
            input: hooked,
            ..base("prefs-chip-drag", "Input page: a chip held mid-drag", "settings", open)
        },
        Scene { side: Some((TabsPos::Left, None)), ..base("side", "Panel of windows at the left (Alt+B hides it)", "windows", Ui { side: 2, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Left, Some(crate::workspace::window_list::Part::Head(0)))), folded: true, ..base("side-groups", "Groups: a header with its count and chevron, a folded group, pointer over a header", "windows", Ui { side: 2, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Left, Some(crate::workspace::window_list::Part::Close(2)))), bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch, Chip::Changes]), input: hooked, ..base("side-hover", "Pointer over a row's cross, chips on", "windows", Ui { side: 2, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Right, Some(crate::workspace::window_list::Part::New))), ..base("side-right", "Panel at the right, pointer over the +", "windows", Ui { side: 2, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, Some(crate::workspace::window_list::Part::Row(1)))), ..base("tabs-top", "Windows as tabs in the title bar, pointer over one", "windows", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, Some(crate::workspace::window_list::Part::Close(2)))), bar: bar(&[Chip::Time, Chip::Dir, Chip::Branch]), input: hooked, ..base("tabs-top-close", "Tabs, pointer over a cross, chips on", "windows", Ui { side: 0, ..Ui::IDLE }) },
        base("side-btn-hover", "Pointer over the panel button, panel hidden", "windows", Ui { side: 1, hover: 5, ..Ui::IDLE }),
        Scene { panes: split(2, panes::Kind::Cols, 1, None), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-2", "Two windows of a group in columns (Alt+\\ or Ctrl+Space on a window in no group makes the group): the one on screen has the accent border and its ring, the other is dimmer with a hollow cursor; the panel lists both under the group", "panes", side_ui) },
        Scene { panes: split(3, panes::Kind::Grid, 2, None), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-3", "Three windows in a group (Ctrl+Space twice): the last takes the whole second row", "panes", side_ui) },
        Scene { panes: split(4, panes::Kind::Grid, 3, None), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-4", "Four windows in a group: a grid of two by two", "panes", side_ui) },
        Scene { panes: split(5, panes::Kind::Grid, 4, None), side: Some((TabsPos::Left, Some(crate::workspace::window_list::Part::Row(2)))), bar: chips3(), ..base("panes-5", "Five windows in a group: three columns on top, the two below share the width; pointer over a window's row in the panel; the rows' status icons (running, failed)", "panes", side_ui) },
        Scene { panes: split(6, panes::Kind::Grid, 0, None), side: Some((TabsPos::Left, Some(crate::workspace::window_list::Part::Close(3)))), bar: chips3(), ..base("panes-6", "Six windows in a group, the first on screen; pointer over the cross of a window's row", "panes", side_ui) },
        Scene { panes: split(3, panes::Kind::Rows, 1, Some((1, false))), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-rows", "Three windows in rows (Alt+-): the cross at the corner of the pane under the pointer", "panes", side_ui) },
        Scene { panes: split(4, panes::Kind::Grid, 0, Some((1, true))), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-cross-hot", "The pointer is on a pane's cross (it closes that window, with the Undo toast; Alt+Shift+W closes the one on screen)", "panes", side_ui) },
        Scene { panes: split(4, panes::Kind::Cols, 2, None), side: Some((TabsPos::Top, Some(crate::workspace::window_list::Part::Row(0)))), list: ListScene { grouped_tabs: true, ..NO_LIST }, bar: chips3(), ..base("panes-tabs-top", "A split in the tabs at the top: the group's chip and a tab for each of its windows, the one on screen lit", "panes", Ui { side: 0, ..Ui::IDLE }) },
        Scene { panes: split(3, panes::Kind::Grid, 1, None), side: Some((TabsPos::Left, None)), bar: chips3(), lang: Lang::Es, ..base("panes-es", "A split in Spanish", "panes", side_ui) },
        Scene { panes: split(2, panes::Kind::Cols, 0, None), bar: chips3(), ..base("panes-no-panel", "Two windows of a group with the panel hidden (Alt+B)", "panes", Ui { side: 1, ..Ui::IDLE }) },
        Scene { panes: resized(3, panes::Kind::Cols, 0, &[(Cols, 0, 0, 0.37)], Some((Cols, 0, 0, false))), bar: chips3(), ..base("panes-resized-cols", "Columns of other sizes (ADR 0045): the first window was made wider by dragging the gap after it, the second gave the room and the third kept its size; the pointer is on that gap, which is lit and shows the column-resize pointer (a double click evens the columns again)", "panes", Ui { side: 1, ..Ui::IDLE }) },
        Scene { panes: resized(2, panes::Kind::Rows, 1, &[(Rows, 0, 0, 0.3)], Some((Rows, 0, 0, true))), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-resized-rows", "Rows being resized: the gap above the window on screen is dragged up (lit stronger while it drags); the shells hear their new size as the boundary crosses a cell", "panes", side_ui) },
        Scene { panes: resized(3, panes::Kind::Grid, 2, &[(Cols, 1, 0, 0.6), (Rows, 0, 0, 0.62)], Some((Cols, 1, 0, false))), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-resized-grid", "A grid of three resized: the gap between the two on top and the one between the rows are moved on their own; the last pane takes the whole width of its row", "panes", side_ui) },
        Scene { panes: resized(4, panes::Kind::Grid, 0, &[(Cols, 1, 0, 0.62), (Cols, 4, 0, 0.4)], Some((Cols, 1, 0, false))), side: Some((TabsPos::Left, None)), bar: chips3(), ..base("panes-resized-tree", "Four windows, [1,2] over [3,4] (ADR 0050): each row has its own gap between its two panes, so the first row's is moved right and the second row's left, and neither touches the other row; the pointer is on the first row's gap", "panes", side_ui) },
        Scene { panes: resized(2, panes::Kind::Cols, 0, &[(Cols, 0, 0, 0.97)], None), bar: chips3(), ..base("panes-resized-min", "A gap dragged as far as it goes: the window beside it keeps 20 columns (Alt+Shift+arrows stop at the same place)", "panes", Ui { side: 1, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { status: BUSY, ..NO_LIST }, ..base("status-side", "Status icons in the panel: the prompt (idle), a ring that turns (a command runs), a red dot (the last command failed); the cyan dot is output that came while it was hidden", "status", side_ui) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { status: BUSY, phase: 0.6, ..NO_LIST }, ..base("status-side-turned", "The same a little later: the ring's bright quarter has gone round", "status", side_ui) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { status: AGENTS, ..NO_LIST }, ..base("status-agents-side", "A window that runs an AI agent shows its mark instead of a ring: Claude at work, faint (arcton), Claude waiting for the user, with an amber dot (servidor), Codex (pruebas), Antigravity (~); the ring is for a command that will end (notas); nothing turns for an agent, so no timer runs for it", "status", side_ui) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, status: AGENTS, ..NO_LIST }, ..base("status-agents-tabs", "The same in the tabs at the top", "status", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Left, Some(window_list::Part::Head(0)))), folded: true, list: ListScene { fold0: true, status: BUSY, ..NO_LIST }, ..base("status-folded", "A folded group shows the window on screen, and its dot turns while a window in it runs a command (the other group is folded too, idle)", "status", side_ui) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, status: BUSY, ..NO_LIST }, ..base("tabs-top-groups", "Groups in the tabs: a container tinted with the group's colour, its chip (dot, name, count), the tab on screen at 16 % of the colour; status icons in the tabs", "tabs", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, status: BUSY, first: 4, ..NO_LIST }, ..base("tabs-top-scrolled", "The tabs scrolled a group on (the wheel moves them a group or a window at a time): the first group is out of sight and the rest start at the left of the strip", "tabs", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, Some(window_list::Part::Head(0)))), list: ListScene { grouped_tabs: true, fold0: true, status: BUSY, ..NO_LIST }, ..base("tabs-top-folded", "A folded group at the top keeps only the window on screen; the pointer is over its chip; the ring turns because a hidden window runs a command", "tabs", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Win(3), over: Over::Win(1, 0.2) }), ..NO_LIST }, ..base("dnd-side-before", "Dragging a window in the panel: it stays at 40 %, its ghost follows the pointer, a 2 px accent line says it would go before servidor, in its group", "drag", side_ui) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Win(3), over: Over::Group(0, 0.5) }), ..NO_LIST }, ..base("dnd-side-into", "Over a group's header: a 2 px ring in the group's colour, the window would go into the group", "drag", side_ui) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Group(0), over: Over::Group(1, 0.9) }), ..NO_LIST }, ..base("dnd-side-group", "Dragging a group: its header is dimmed and the line is after the block of the group it is over", "drag", side_ui) },
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Win(0), over: Over::Blank }), ..NO_LIST }, ..base("dnd-side-end", "Over the empty part of the panel: out of its group, last", "drag", side_ui) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Win(3), over: Over::Win(1, 0.2) }), ..NO_LIST }, ..base("dnd-tabs-before", "Dragging a tab: a vertical accent line before the tab it is over, which would take its group", "drag", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Win(3), over: Over::Group(0, 0.5) }), ..NO_LIST }, ..base("dnd-tabs-into", "A tab over a group's chip: the ring in the group's colour", "drag", Ui { side: 0, ..Ui::IDLE }) },
        Scene { side: Some((TabsPos::Top, None)), list: ListScene { grouped_tabs: true, drag: Some(DragScene { grab: crate::workspace::dnd::Grab::Group(0), over: Over::Group(1, 0.8) }), ..NO_LIST }, ..base("dnd-tabs-group", "Dragging a group by its chip: the line is after the group it is over", "drag", Ui { side: 0, ..Ui::IDLE }) },
        Scene { font: font(300, 0.0, 1.0), ..base("font-light", "Weight 300 (light)", "font", Ui::IDLE) },
        Scene { font: font(500, 0.0, 1.0), ..base("font-medium", "Weight 500 (medium)", "font", Ui::IDLE) },
        Scene { font: font(400, 1.0, 1.0), ..base("font-spaced", "Letter spacing +1 px", "font", Ui::IDLE) },
        Scene { font: font(400, 0.0, 1.3), ..base("font-tall", "Line height 1.3", "font", Ui::IDLE) },
        base("hosts-hover", "Pointer over the servers' button (Alt+H), left of the gear", "servers", Ui { hover: 7, ..Ui::IDLE }),
        Scene { side: Some((TabsPos::Left, None)), list: ListScene { status: REMOTE, ..NO_LIST }, hosts: hs(|_, _| {}), ..base("hosts", "The panel of SSH servers (Alt+H) where the settings go: the search and the line of keys fixed, the servers last used first; web has a session open (a green light, “connected”, and its window in the list is named web with a cyan dot), the selected row shows its two buttons (open in a new window, edit)", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, _| p.over(HostHit::Tool(2, Tool::Window))), ..base("hosts-row-hover", "Pointer over a row's “open in a new window” button: the row is lit and shows its buttons instead of when it was used", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, b| p.search("pro", b)), ..base("hosts-search", "Typing filters by alias (or initials, then by address and user); the first Esc clears it, the second closes", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: Some(HostsScene { book: Vec::new, setup: |_, _| {} }), ..base("hosts-empty", "No servers yet: what to do", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, b| {
            p.edit(b, None, None, false);
            p.paste("ssh -i ~/.ssh/keys/api.pem root@203.0.113.9 -p 2200", b);
        }), ..base("hosts-new", "+ Server: a long ssh command pasted fills the form and proposes a name; Enter saves it; the command it amounts to below", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, b| {
            p.edit(b, None, Some(ssh::Form { alias: "web".into(), hostname: "10.0.0.1".into(), port: "99999".into(), ..ssh::Form::default() }), true);
            p.focus_on(Focus::Field(Fld::Port));
            p.scroll_to_end(b);
        }), ..base("hosts-errors", "A form with errors, shown once touched (Enter brings them into view): Save is off, dimmed", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, b| {
            p.edit(b, Some(3), None, false);
            p.over(HostHit::Btn(Btn::Delete));
        }), ..base("hosts-edit", "Editing a server: Delete at the left in red (the pointer over it), Duplicate, Cancel, Save; what it runs on arrival", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, _| {
            p.import(Ok("Include ~/.config/axon/ssh_config\nServerAliveInterval 30\n\nHost web\n    HostName 10.10.0.11\n    User deploy\n\nHost github.com\n    User git\n\nHost bastion\n    HostName 198.51.100.4\n    Port 2222\n    Prot 22\n".into()));
        }), ..base("hosts-import", "Import ~/.ssh/config (More): what the file has, what it defines, its mistakes by line, Import n for the new ones", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), hosts: hs(|p, b| p.export(ssh::write_config(b), "~/.config/axon/ssh_config".into())), ..base("hosts-export", "Export: axon's own file, which ~/.ssh/config includes", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), lang: Lang::Es, list: ListScene { status: REMOTE, ..NO_LIST }, hosts: hs(|_, _| {}), ..base("hosts-es", "The panel of servers in Spanish", "servers", hosts_ui) },
        Scene { side: Some((TabsPos::Left, None)), lang: Lang::Es, hosts: hs(|p, b| p.edit(b, Some(3), None, false)), ..base("hosts-es-edit", "Editing in Spanish: the footer's four buttons do not fit one row, so Save goes under", "servers", hosts_ui) },
    ]
}

fn render(s: &Scene) -> (Vec<u32>, usize, usize) {
    i18n::set(s.lang);
    let mut soft = Soft::new(&s.font, s.opacity);
    soft.cursor_color = crate::base::cell::pack(palette::CURSOR.r, palette::CURSOR.g, palette::CURSOR.b, 255);
    soft.set_title(s.title.split_once('|').map_or(s.title, |t| t.0), s.title.split_once('|').map_or("", |t| t.1));
    soft.set_ui(s.ui);
    let (cw, ch) = soft.cell();
    let side_w = if matches!(s.side, Some((TabsPos::Left | TabsPos::Right, _))) { 220 } else { 0 };
    let tabs = s.side.map_or(TabsPos::Left, |(pos, _)| pos);
    let prefs_w = if s.prefs.is_some() || s.hosts.is_some() { crate::render::soft::Dock::panel_width(W) } else { 0 };
    soft.set_docks(Dock { w: side_w, left: tabs != TabsPos::Right }, Dock { w: prefs_w, left: tabs == TabsPos::Right });
    if s.side.is_some() {
        soft.set_tabs_top(tabs == TabsPos::Top);
    }
    let (cols, rows) = session::grid_size(W - side_w - prefs_w, H, cw, ch, soft.pad, soft.top, soft.bottom);
    let (ml, mt, mb) = geom::margins(s.ui.maximized);
    let (w, h) = (W as usize + 2 * ml, H as usize + mt + mb);
    let mut fb = vec![0u32; w * h];
    let (ctx, chips) = s.bar.clone().unwrap_or_default();
    if let Some(ps) = s.panes {
        let ws = soft.workspace(W, H);
        let t = ps.tracks(ws, &soft);
        let slots: Vec<Slot> = (0..ps.n).map(|i| Slot { rect: panes::rect(ps.kind, ps.n, i, ws, &t), focus: i == ps.focus, framed: ps.n > 1 }).collect();
        soft.set_layout(&slots);
        soft.set_handle(ps.edge.and_then(|(axis, node, k, drags)| Some((panes::edge_line(ps.kind, ps.n, ws, &t, panes::Edge { axis, node, k })?, drags))));
        let grids: Vec<panes::Grid> = slots.iter().map(|sl| soft.grid(sl.rect, sl.framed)).collect();
        soft.set_status("zsh", "main", grids[ps.focus].cols, grids[ps.focus].rows);
        for (i, g) in grids.iter().enumerate() {
            let mut term = Term::new(Config::default(), &session::Size { cols: g.cols, rows: g.rows }, VoidListener);
            Processor::<crate::term::StdSyncHandler>::new().advance(&mut term, pane_text(i).as_bytes());
            soft.select(i);
            soft.set_dim(if i == ps.focus { 255 } else { UNFOCUSED });
            let hover = s.hover.filter(|_| i == ps.focus).and_then(|l| crate::term::view::fold(&term, true).row(l as i32));
            let (mut c, mut view, history) = (bar::Chips::default(), View::new(), demo_history(&ctx));
            c.frame(bar::Frame { on: s.bar.is_some(), changed: true, focused: s.ui.focused && i == ps.focus, hover }, &history, &mut term, &mut view, &mut Target { soft: &mut soft, fb: &mut fb, w, h });
            c.paint(&history, &chips, &view, &mut soft, &mut fb, (w, h));
        }
        soft.set_dim(255);
        soft.select(0);
        if let Some((i, hot)) = ps.cross {
            soft.paint_pane_close(&mut fb, i, hot);
        }
    } else {
        let mut term = Term::new(Config::default(), &session::Size { cols, rows }, VoidListener);
        let mut p: Processor = Processor::new();
        p.advance(&mut term, s.input.as_bytes());
        if let Some((line, len)) = s.select {
            let mut sel = Selection::new(SelectionType::Simple, Point::new(Line(line), Column(1)), Side::Left);
            sel.update(Point::new(Line(line), Column(len)), Side::Right);
            term.selection = Some(sel);
        }
        soft.set_status("zsh", "main", cols, rows);
        let hover = s.hover.and_then(|l| crate::term::view::fold(&term, true).row(l as i32));
        let (mut c, mut view, history) = (bar::Chips::default(), View::new(), demo_history(&ctx));
        c.frame(bar::Frame { on: s.bar.is_some(), changed: true, focused: s.ui.focused, hover }, &history, &mut term, &mut view, &mut Target { soft: &mut soft, fb: &mut fb, w, h });
        c.paint(&history, &chips, &view, &mut soft, &mut fb, (w, h));
    }
    if let Some((pos, hover)) = s.side {
        const NAMES: [&str; 12] = ["arcton", "servidor", "pruebas", "logs", "build", "docs", "api", "web", "db", "cache", "queue", "cron"];
        type Row<'a> = (&'a str, bool, bool, Status);
        let (rows, win_group, cur): (Vec<Row>, Vec<Option<usize>>, usize) = match s.panes {
            Some(ps) => {
                let mut rows: Vec<_> = (0..ps.n).map(|j| (NAMES[j % NAMES.len()], j == ps.focus, false, pane_status(j))).collect();
                rows.extend([("~", false, false, Status::Idle), ("notas", false, false, Status::Idle)]);
                let mut of = vec![Some(0); ps.n];
                of.extend([None, Some(1)]);
                (rows, of, ps.focus)
            }
            None => {
                let titles = [("arcton", true, false), ("servidor", false, false), ("pruebas", false, true), ("~", false, false), ("notas", false, false)];
                let rows = titles.into_iter().zip(s.list.status).map(|((t, sel, un), st)| (if st == Status::Remote { "web" } else { t }, sel, un, st)).collect();
                (rows, vec![Some(0), Some(0), Some(0), None, Some(1)], 0)
            }
        };
        let members = win_group.iter().filter(|g| **g == Some(0)).count();
        let mut items = crate::workspace::window_list::Items::default();
        for (i, &(title, selected, unread, st)) in rows.iter().enumerate() {
            let title = if s.edit.is_some_and(|(wi, ..)| wi == i) { "" } else { title };
            items.push_win(title, selected, unread, 0, st);
        }
        let group = |name: &str, color, collapsed, count, busy| crate::workspace::groups::GroupItem { id: 0, name: name.to_string(), color, collapsed, count, busy, label_w: 0 };
        let running = |ws: &[usize]| ws.iter().any(|&w| s.list.status[w] == Status::Running);
        let mut groups = [group("arcton", 1, s.list.fold0, members, s.list.fold0 && running(&[0, 1, 2])), group("docs", 3, s.folded, 1, s.folded && running(&[4]))];
        crate::workspace::window_list::measure(&mut groups, &soft);
        let folds = [s.list.fold0, s.folded];
        let (ox, oy) = soft.origin();
        let edit = s.edit.map(|(wi, text, all)| (wi, text, text.chars().count(), all.then(|| (0, text.chars().count()))));
        let top = matches!((pos, soft.side_rect()), (TabsPos::Top, _) | (_, None));
        let entries = if top && !s.list.grouped_tabs {
            (0..items.len()).map(|win| crate::workspace::window_list::Entry::Row { win, grouped: false }).collect()
        } else if top {
            crate::workspace::window_list::top_entries(&win_group, &folds, cur)
        } else {
            crate::workspace::window_list::entries(&win_group, &folds, &vec![1; win_group.len()], Some(cur))
        };
        let (x0, x1) = (chrome::TABS_X0 as i32, W as i32 - chrome::TABS_FROM_RIGHT as i32);
        let panel = soft.side_rect().map(|rect| (rect, ((rect.0 - ox) as i32, (rect.1 - oy) as i32, (rect.2 - rect.0) as i32, (rect.3 - rect.1) as i32)));
        let layout = match panel {
            Some((_, b)) if !top => crate::workspace::window_list::Layout::Side { x0: b.0, y0: b.1, w: b.2, entries: &entries },
            _ => crate::workspace::window_list::Layout::Top { x0, x1, entries: &entries, groups: &groups, first: s.list.first },
        };
        let drag = s.list.drag.and_then(|d| {
            let r = layout.grab_box(d.grab)?;
            let at = |b: (i32, i32, i32, i32), f: f32| if top { (b.0 as f32 + b.2 as f32 * f, b.1 as f32 + b.3 as f32 / 2.0) } else { (b.0 as f32 + b.2 as f32 / 2.0, b.1 as f32 + b.3 as f32 * f) };
            let pointer = match d.over {
                Over::Win(w, f) => at(layout.grab_box(crate::workspace::dnd::Grab::Win(w))?, f),
                Over::Group(g, f) => at(layout.grab_box(crate::workspace::dnd::Grab::Group(g))?, f),
                Over::Blank => match panel {
                    Some((_, b)) if !top => ((b.0 + b.2 / 2) as f32, (b.1 + b.3 - 60) as f32),
                    _ => ((x1 - 40) as f32, r.1 as f32 + 10.0),
                },
            };
            let target = layout.target(d.grab, pointer.0, pointer.1);
            let region = match panel {
                Some((_, b)) if !top => b,
                _ => (x0, r.1, x1 - x0, r.3),
            };
            let off = (24.0f32.min(r.2 as f32 / 2.0), r.3 as f32 / 2.0);
            Some(window_list::Dragging { grab: d.grab, target, at: window_list::ghost_at(region, (r.2, r.3), pointer, off) })
        });
        let look = window_list::Look { hover, drag, phase: s.list.phase };
        if top {
            soft.clear_rect(&mut fb, (ox + x0 as usize, oy, ox + x1 as usize, oy + chrome::TITLE_H));
            crate::workspace::window_list::paint_top(&soft, &mut fb, (x0, x1), s.list.first, window_list::Scene { entries: &entries, groups: &groups, items: &items, look }, &mut Vec::new());
            if let Some((wi, text, caret, sel)) = edit {
                crate::workspace::window_list::paint_rename(&soft, &mut fb, layout, wi, &crate::workspace::window_list::Edit { text, caret, sel }, hover, &mut Vec::new());
            }
        } else if let Some((rect, b)) = panel {
            soft.clear_rect(&mut fb, rect);
            crate::workspace::window_list::paint(&soft, &mut fb, b, pos == TabsPos::Left, i18n::tr(i18n::Str::Windows), window_list::Scene { entries: &entries, groups: &groups, items: &items, look }, &mut Vec::new());
            if let Some((wi, text, caret, sel)) = edit {
                crate::workspace::window_list::paint_rename(&soft, &mut fb, layout, wi, &crate::workspace::window_list::Edit { text, caret, sel }, hover, &mut Vec::new());
            }
        }
        if let Some(phase) = s.list.respin {
            let bottom = panel.map_or(0, |(_, b)| b.1 + b.3);
            window_list::paint_spin(&soft, &mut fb, layout, bottom, window_list::Scene { entries: &entries, groups: &groups, items: &items, look: window_list::Look { phase, ..look } });
        }
    }
    if let (Some(pf), Some(rect), Some(b)) = (&s.prefs, soft.prefs_rect(), soft.prefs_box((W, H))) {
        let families = vec![("DejaVu Sans Mono".to_string(), "/x/a.ttf".into()), ("JetBrains Mono".to_string(), "/x/b.ttf".into())];
        let input = match &s.bar {
            Some((_, chips)) => crate::config::InputCfg { inline: true, chips: chips.clone(), clock24: false, ..Default::default() },
            None => crate::config::InputCfg::default(),
        };
        let mut panel = Settings::new(&s.font, s.opacity, families).with_input(&input).with_windows(&pf.windows).with_blur(pf.blur.0, pf.blur.1).with_ui_font();
        panel.place(b, tabs == TabsPos::Right);
        panel.page = pf.page;
        panel.focus = pf.focus;
        panel.tabs_focus = pf.tabs;
        if let Some((chip, at)) = pf.hold {
            panel.hold(chip, at);
        }
        (panel.sel, panel.hover) = (pf.sel, pf.hover);
        for c in pf.typing.chars() {
            panel.key(&crate::platform::Key { text: c.to_string(), ..Default::default() });
        }
        panel.scroll_by(pf.scroll);
        soft.clear_rect(&mut fb, rect);
        panel.draw(&mut fb, w, h, (ml, mt));
    }
    if let (Some(HostsScene { book, setup }), Some(rect), Some(b)) = (s.hosts, soft.prefs_rect(), soft.prefs_box((W, H))) {
        let book = book();
        let live = (0..book.len()).map(|i| i == 0).collect();
        let mut panel = Hosts::new(&book, live).with_local("alice");
        panel.place(b, tabs == TabsPos::Right, false, &book);
        setup(&mut panel, &book);
        soft.clear_rect(&mut fb, rect);
        panel.draw(&mut fb, w, h, (ml, mt), &book);
    }
    i18n::set(Lang::En);
    (fb, w, h)
}

#[test]
#[ignore = "writes design/frames; run through scripts/design.sh"]
fn frames() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/frames");
    std::fs::create_dir_all(&dir).unwrap();
    let mut list = String::new();
    for s in scenes() {
        let (fb, w, h) = render(&s);
        std::fs::write(dir.join(format!("{}.png", s.name)), png(&fb, w, h)).unwrap();
        let (ox, oy, _) = geom::margins(s.ui.maximized);
        list += &format!(
            "    {{ name: {:?}, label: {:?}, group: {:?}, w: {w}, h: {h}, ox: {ox}, oy: {oy}, opacity: {} }},\n",
            s.name, s.label, s.group, s.opacity
        );
    }
    let (ox, oy, _) = geom::margins(false);
    for f in overlay_scenes::frames() {
        std::fs::write(dir.join(format!("{}.png", f.name)), png(&f.fb, f.w, f.h)).unwrap();
        list += &format!(
            "    {{ name: {:?}, label: {:?}, group: \"overlays\", w: {}, h: {}, ox: {ox}, oy: {oy}, opacity: {OPACITY} }},\n",
            f.name, f.label, f.w, f.h
        );
    }
    for f in overview_scenes::frames() {
        std::fs::write(dir.join(format!("{}.png", f.name)), png(&f.fb, f.w, f.h)).unwrap();
        list += &format!(
            "    {{ name: {:?}, label: {:?}, group: \"overview\", w: {}, h: {}, ox: {ox}, oy: {oy}, opacity: {OPACITY} }},\n",
            f.name, f.label, f.w, f.h
        );
    }
    for f in group_scenes::frames() {
        std::fs::write(dir.join(format!("{}.png", f.name)), png(&f.fb, f.w, f.h)).unwrap();
        list += &format!(
            "    {{ name: {:?}, label: {:?}, group: \"groups\", w: {}, h: {}, ox: {ox}, oy: {oy}, opacity: {OPACITY} }},\n",
            f.name, f.label, f.w, f.h
        );
    }
    std::fs::write(dir.join("frames.js"), tokens(&list)).unwrap();
}

fn tokens(frames: &str) -> String {
    let hex = |c: crate::base::rgb::Rgb| format!("\"#{:02x}{:02x}{:02x}\"", c.r, c.g, c.b);
    let ansi: Vec<String> = (0..16).map(|i| hex(palette::named(i))).collect();
    let soft = Soft::new(&FontCfg::sized(PX), OPACITY);
    let (cw, ch) = soft.cell();
    let stamp = std::env::var("AXON_DESIGN_STAMP").unwrap_or_default();
    format!(
        "// Generated by `scripts/design.sh` (src/design.rs). Do not edit.\n\
window.AXON_DESIGN = {{\n  stamp: {stamp:?},\n  window: {{ w: {W}, h: {H} }},\n  frames: [\n{frames}  ],\n  tokens: {{\n\
    radius: {}, titleBar: {}, opacity: {OPACITY}, fontPx: {PX}, cell: [{cw}, {ch}], pad: {}, top: {},\n\
    shadow: \"spread {} px, cast {} px down; margin {} px left and right, {} px above, {} px below\",\n\
    fg: {}, bg: {}, cursor: {}, selection: {},\n    ansi: [{}],\n  }},\n}};\n",
        chrome::RADIUS,
        chrome::TITLE_H,
        soft.pad,
        soft.top,
        geom::SHADOW_BLUR,
        geom::SHADOW_DY,
        geom::margins(false).0,
        geom::margins(false).1,
        geom::margins(false).2,
        hex(palette::FG),
        hex(palette::BG),
        hex(palette::CURSOR),
        hex(palette::SELECTION_BG),
        ansi.join(", "),
    )
}
