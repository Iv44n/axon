use crate::{
    config::TabsPos,
    workspace::groups::GroupItem,
    base::i18n::{Str, tr},
    render::icons::Icon,
    ui::list::{Entry, List, Mark},
};

pub const TAG: u32 = 0x434d_444b;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    NewWindow,
    NewGroup,
    NewPane,
    SplitCols,
    SplitRows,
    Overview,
    TogglePanel,
    Tabs(TabsPos),
    HistorySearch,
    ClearScreen,
    Settings,
    CloseWindow,
    ClosePane,
    Ungroup,
    Wider,
    Narrower,
    Taller,
    Shorter,
    EvenPanes,
    Window(u32),
    Group(u32),
    Fold(u32),
    Hosts,
    Ssh(u32),
}

const FIXED: [Cmd; 22] = [
    Cmd::NewWindow,
    Cmd::NewGroup,
    Cmd::NewPane,
    Cmd::SplitCols,
    Cmd::SplitRows,
    Cmd::Overview,
    Cmd::TogglePanel,
    Cmd::Tabs(TabsPos::Left),
    Cmd::Tabs(TabsPos::Right),
    Cmd::Tabs(TabsPos::Top),
    Cmd::HistorySearch,
    Cmd::ClearScreen,
    Cmd::Settings,
    Cmd::CloseWindow,
    Cmd::ClosePane,
    Cmd::Ungroup,
    Cmd::Wider,
    Cmd::Narrower,
    Cmd::Taller,
    Cmd::Shorter,
    Cmd::EvenPanes,
    Cmd::Hosts,
];

const KIND: u32 = 3 << 30;
const WINDOW: u32 = 1 << 30;
const GROUP: u32 = 2 << 30;
const FOLD: u32 = 3 << 30;
const MAX_N: u32 = !KIND;
const SSH: u32 = 1 << 29;

pub fn short(id: u64) -> u32 {
    (id & MAX_N as u64) as u32
}

impl Cmd {
    pub fn id(self) -> u32 {
        match self {
            Cmd::Window(n) => WINDOW | n.min(MAX_N),
            Cmd::Group(n) => GROUP | n.min(MAX_N),
            Cmd::Fold(n) => FOLD | n.min(MAX_N),
            Cmd::Ssh(n) => SSH | n.min(SSH - 1),
            c => FIXED.iter().position(|&f| f == c).map_or(0, |i| i as u32 + 1),
        }
    }

    pub fn from_id(id: u32) -> Option<Cmd> {
        let n = id & MAX_N;
        match id & KIND {
            0 if id & SSH != 0 => Some(Cmd::Ssh(id & (SSH - 1))),
            0 => FIXED.get((id as usize).checked_sub(1)?).copied(),
            WINDOW => Some(Cmd::Window(n)),
            GROUP => Some(Cmd::Group(n)),
            FOLD => Some(Cmd::Fold(n)),
            _ => None,
        }
    }
}

pub struct WinInfo {
    pub id: u64,
    pub title: String,
    pub place: String,
    pub group: Option<usize>,
}

pub struct HostInfo {
    pub index: u32,
    pub alias: String,
    pub target: String,
    pub hostname: String,
}

pub struct State<'a> {
    pub wins: &'a [WinInfo],
    pub hosts: &'a [HostInfo],
    pub groups: &'a [GroupItem],
    pub cur: usize,
    pub panes: usize,
    pub split: (usize, usize),
    pub overview: bool,
}

mod kw {
    pub const NEW_WINDOW: &str = "tab pestaña";
    pub const NEW_GROUP: &str = "agrupar";
    pub const NEW_PANE: &str = "split dividir panel pane space espacio";
    pub const SPLIT: &str = "pane panel dividir";
    pub const OVERVIEW: &str = "ventanas tarjetas windows cards";
    pub const PANEL: &str = "lateral barra sidebar side";
    pub const PLACE: &str = "panel posición lateral position side tabs pestañas";
    pub const HISTORY: &str = "comandos anteriores previous commands";
    pub const CLEAR: &str = "clear borrar";
    pub const SETTINGS: &str = "fuente tamaño opacidad chips font size opacity preferences";
    pub const CLOSE: &str = "cerrar close";
    pub const CLOSE_PANE: &str = "cerrar close split dividir";
    pub const UNGROUP: &str = "grupo group disolver quitar remove";
    pub const GROUP: &str = "grupo group";
    pub const FOLD: &str = "grupo group fold plegar collapse expand contraer expandir";
    pub const RESIZE: &str = "agrandar achicar tamaño redimensionar ampliar reducir panel resize size bigger smaller grow shrink pane split";
    pub const HOSTS: &str = "ssh alias conectar servidor ip connect server host";
    pub const SERVER: &str = "servidor conectar server connect";
}

fn window_keys(i: usize) -> String {
    if i < 9 { format!("Alt+{}", i + 1) } else { String::new() }
}

fn count(n: usize) -> String {
    format!("{n} {}", tr(if n == 1 { Str::CmdWindowOne } else { Str::CmdWindowMany }))
}

pub fn build(s: &State) -> List {
    let mut list = List::default();
    let actions = tr(Str::OvGroupActions);
    let space = format!("Ctrl+{}", tr(Str::KeySpace));
    let mut act = |cmd: Cmd, label: &str, keys: &str, icon: Icon, keywords: &str| {
        list.push(Entry { label, keys, keywords, group: actions, mark: Mark::Icon(icon), id: cmd.id(), ..Entry::default() });
    };
    act(Cmd::NewWindow, tr(Str::OvActNewWindow), "Alt+N", Icon::Plus, kw::NEW_WINDOW);
    act(Cmd::NewGroup, tr(Str::OvActNewGroup), "Alt+G", Icon::Group, kw::NEW_GROUP);
    act(Cmd::NewPane, tr(Str::CmdNewPane), &space, Icon::Split, kw::NEW_PANE);
    act(Cmd::SplitCols, tr(Str::OvActSplit), "Alt+\\", Icon::Split, kw::SPLIT);
    act(Cmd::SplitRows, tr(Str::CmdSplitRows), "Alt+-", Icon::Split, kw::SPLIT);
    if s.overview {
        act(Cmd::Overview, tr(Str::OvActOverview), "Alt+O", Icon::Grid, kw::OVERVIEW);
    }
    act(Cmd::Hosts, tr(Str::HostsTitle), "Alt+H", Icon::Host, kw::HOSTS);
    act(Cmd::TogglePanel, tr(Str::OvActPanel), "Alt+B", Icon::Panel, kw::PANEL);
    act(Cmd::Tabs(TabsPos::Left), tr(Str::CmdTabsLeft), "", Icon::Panel, kw::PLACE);
    act(Cmd::Tabs(TabsPos::Right), tr(Str::CmdTabsRight), "", Icon::Panel, kw::PLACE);
    act(Cmd::Tabs(TabsPos::Top), tr(Str::CmdTabsTop), "", Icon::Panel, kw::PLACE);
    act(Cmd::HistorySearch, tr(Str::CmdHistory), "Ctrl+R", Icon::Lines, kw::HISTORY);
    act(Cmd::ClearScreen, tr(Str::CmdClear), "Ctrl+L", Icon::Lines, kw::CLEAR);
    act(Cmd::Settings, tr(Str::SettingsTitle), "Ctrl+,", Icon::Gear, kw::SETTINGS);
    act(Cmd::CloseWindow, tr(Str::OvActClose), "Alt+W", Icon::Cross, kw::CLOSE);
    if s.panes > 1 {
        act(Cmd::ClosePane, tr(Str::CmdClosePane), "Alt+Shift+W", Icon::Cross, kw::CLOSE_PANE);
    }
    if s.wins.get(s.cur).is_some_and(|w| w.group.is_some()) {
        act(Cmd::Ungroup, tr(Str::CmdUngroup), "Alt+Shift+G", Icon::Group, kw::UNGROUP);
    }
    if s.split.0 > 1 {
        act(Cmd::Wider, tr(Str::CmdWider), "Alt+Shift+\u{2192}", Icon::Split, kw::RESIZE);
        act(Cmd::Narrower, tr(Str::CmdNarrower), "Alt+Shift+\u{2190}", Icon::Split, kw::RESIZE);
    }
    if s.split.1 > 1 {
        act(Cmd::Taller, tr(Str::CmdTaller), "Alt+Shift+\u{2191}", Icon::Split, kw::RESIZE);
        act(Cmd::Shorter, tr(Str::CmdShorter), "Alt+Shift+\u{2193}", Icon::Split, kw::RESIZE);
    }
    if s.split.0 > 1 || s.split.1 > 1 {
        act(Cmd::EvenPanes, tr(Str::CmdEvenPanes), "Alt+=", Icon::Grid, kw::RESIZE);
    }

    let windows = tr(Str::Windows);
    for (i, w) in s.wins.iter().enumerate() {
        let group = w.group.and_then(|g| s.groups.get(g));
        let desc = match group {
            Some(g) => format!("{} \u{b7} {}", w.place, g.name),
            None => w.place.clone(),
        };
        let keys = window_keys(i);
        let keywords = group.map_or("", |g| g.name.as_str());
        list.push(Entry { label: &w.title, desc: &desc, keywords, keys: &keys, group: windows, mark: Mark::Icon(Icon::Prompt), id: Cmd::Window(short(w.id)).id() });
    }

    let heading = tr(Str::OvGroupGroups);
    for x in s.groups {
        list.push(Entry { label: &x.name, desc: &count(x.count), keywords: kw::GROUP, group: heading, mark: Mark::Dot(x.color), id: Cmd::Group(x.id).id(), ..Entry::default() });
    }
    for x in s.groups {
        let verb = tr(if x.collapsed { Str::CmdUnfold } else { Str::CmdFold });
        let label = format!("{verb} {}", x.name);
        list.push(Entry { label: &label, keywords: kw::FOLD, group: heading, mark: Mark::Dot(x.color), id: Cmd::Fold(x.id).id(), ..Entry::default() });
    }

    let heading = tr(Str::HostsGroup);
    for h in s.hosts {
        let label = format!("ssh {}", h.alias);
        let keywords = format!("{} {}", kw::SERVER, h.hostname);
        list.push(Entry { label: &label, desc: &h.target, keywords: &keywords, group: heading, mark: Mark::Dot(2), id: Cmd::Ssh(h.index).id(), ..Entry::default() });
    }
    list.filter("");
    list
}

#[cfg(test)]
pub fn sample() -> (Vec<WinInfo>, Vec<GroupItem>) {
    let win = |id, title: &str, place: &str, group| WinInfo { id, title: title.into(), place: place.into(), group };
    (
        vec![
            win(0, "arcton", "~/lab/apps/arcton", Some(0)),
            win(1, "servidor", "~/lab/apps/arcton", Some(0)),
            win(2, "pruebas", "~/lab/apps/arcton", Some(0)),
            win(3, "~", "~", None),
        ],
        vec![GroupItem { id: 0, name: "arcton".into(), color: 1, collapsed: false, count: 3, busy: false, label_w: 0 }],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state<'a>(wins: &'a [WinInfo], groups: &'a [GroupItem]) -> State<'a> {
        State { wins, hosts: &[], groups, cur: 3, panes: 1, split: (1, 1), overview: false }
    }

    fn shown(l: &List) -> Vec<Cmd> {
        (0..l.len()).map(|n| Cmd::from_id(l.id(l.index(n).unwrap())).unwrap()).collect()
    }

    fn found(wins: &[WinInfo], groups: &[GroupItem], query: &str) -> Vec<Cmd> {
        let mut l = build(&state(wins, groups));
        l.filter(query);
        shown(&l)
    }

    #[test]
    fn every_command_has_its_own_id_and_the_id_gives_it_back() {
        let mut ids = std::collections::HashSet::new();
        let all = FIXED.iter().copied().chain([Cmd::Window(0), Cmd::Window(9), Cmd::Window(MAX_N), Cmd::Group(0), Cmd::Group(3), Cmd::Fold(0), Cmd::Fold(7), Cmd::Fold(MAX_N), Cmd::Ssh(0), Cmd::Ssh(5), Cmd::Ssh(SSH - 1)]);
        for c in all {
            assert!(ids.insert(c.id()), "{c:?} shares its id");
            assert_eq!(Cmd::from_id(c.id()), Some(c), "{c:?}");
        }
        assert_eq!(Cmd::from_id(0), None, "zero is nothing");
        assert_eq!(Cmd::from_id(FIXED.len() as u32 + 1), None);
        assert_eq!(Cmd::from_id(4 << 16), None);
    }

    #[test]
    fn the_palette_lists_the_actions_then_the_windows_then_the_groups() {
        let (wins, groups) = sample();
        let l = build(&state(&wins, &groups));
        let cmds = shown(&l);
        assert_eq!(cmds.len(), 14 + 4 + 2, "{cmds:?}");
        assert_eq!(&cmds[..3], &[Cmd::NewWindow, Cmd::NewGroup, Cmd::NewPane], "the reference's order");
        assert_eq!(cmds[13], Cmd::CloseWindow);
        assert_eq!(&cmds[14..], &[Cmd::Window(0), Cmd::Window(1), Cmd::Window(2), Cmd::Window(3), Cmd::Group(0), Cmd::Fold(0)]);
        assert!(!cmds.contains(&Cmd::Overview), "no overview, no entry");
        let heads: Vec<&str> = (0..l.len()).map(|n| l.group(l.index(n).unwrap())).fold(Vec::new(), |mut v, g| {
            if v.last() != Some(&g) {
                v.push(g);
            }
            v
        });
        assert_eq!(heads, [tr(Str::OvGroupActions), tr(Str::Windows), tr(Str::OvGroupGroups)]);
    }

    #[test]
    fn the_first_fifteen_rows_are_the_references_actions_in_its_order() {
        let (wins, groups) = sample();
        for (cur, panes) in [(3, 1), (0, 1), (0, 3)] {
            let cmds = shown(&build(&State { wins: &wins, hosts: &[], groups: &groups, cur, panes, split: (panes, 1), overview: true }));
            assert_eq!(
                &cmds[..15],
                [
                    Cmd::NewWindow,
                    Cmd::NewGroup,
                    Cmd::NewPane,
                    Cmd::SplitCols,
                    Cmd::SplitRows,
                    Cmd::Overview,
                    Cmd::Hosts,
                    Cmd::TogglePanel,
                    Cmd::Tabs(TabsPos::Left),
                    Cmd::Tabs(TabsPos::Right),
                    Cmd::Tabs(TabsPos::Top),
                    Cmd::HistorySearch,
                    Cmd::ClearScreen,
                    Cmd::Settings,
                    Cmd::CloseWindow,
                ],
                "cur {cur}, {panes} panes"
            );
        }
    }

    #[test]
    fn some_actions_are_listed_only_where_they_apply() {
        let (wins, groups) = sample();
        let with = |cur, panes, overview| {
            let l = build(&State { wins: &wins, hosts: &[], groups: &groups, cur, panes, split: (panes, 1), overview });
            shown(&l)
        };
        assert!(with(0, 1, false).contains(&Cmd::Ungroup));
        assert!(!with(3, 1, false).contains(&Cmd::Ungroup));
        assert!(!with(0, 1, false).contains(&Cmd::ClosePane));
        assert!(with(0, 2, false).contains(&Cmd::ClosePane));
        let cmds = with(0, 1, true);
        let at = cmds.iter().position(|&c| c == Cmd::Overview).unwrap();
        assert_eq!(cmds[at - 1], Cmd::SplitRows);
        assert_eq!(cmds[at + 1], Cmd::Hosts, "then the servers, as the reference (less its full screen)");
        let cmds = with(0, 2, true);
        let close = cmds.iter().position(|&c| c == Cmd::CloseWindow).unwrap();
        assert_eq!(&cmds[close + 1..close + 3], &[Cmd::ClosePane, Cmd::Ungroup]);
        assert!(shown(&build(&State { wins: &[], hosts: &[], groups: &[], cur: 0, panes: 1, split: (1, 1), overview: false })).len() >= 14);
    }

    #[test]
    fn resizing_is_listed_for_the_axes_the_split_has_and_found_by_its_words() {
        let (wins, groups) = sample();
        let with = |split, query: &str| {
            let mut l = build(&State { wins: &wins, hosts: &[], groups: &groups, cur: 0, panes: 3, split, overview: false });
            l.filter(query);
            shown(&l)
        };
        let all = [Cmd::Wider, Cmd::Narrower, Cmd::Taller, Cmd::Shorter, Cmd::EvenPanes];
        let listed = |split| all.iter().copied().filter(|c| with(split, "").contains(c)).collect::<Vec<_>>();
        assert_eq!(listed((1, 1)), [], "no split, nothing to resize");
        assert_eq!(listed((3, 1)), [Cmd::Wider, Cmd::Narrower, Cmd::EvenPanes]);
        assert_eq!(listed((1, 3)), [Cmd::Taller, Cmd::Shorter, Cmd::EvenPanes]);
        assert_eq!(listed((2, 2)), all);
        let cmds = with((2, 2), "");
        let ungroup = cmds.iter().position(|&c| c == Cmd::Ungroup).unwrap();
        assert_eq!(&cmds[ungroup + 1..ungroup + 6], all);
        for q in ["agrandar", "achicar", "resize", "tamaño"] {
            assert!(with((2, 2), q).contains(&Cmd::Wider) || with((2, 2), q).contains(&Cmd::Shorter), "{q}");
        }
    }

    #[test]
    fn the_servers_come_last_as_ssh_aliases_found_by_their_address_too() {
        let (wins, groups) = sample();
        let hosts = [
            HostInfo { index: 3, alias: "produccion".into(), target: "admin@192.168.1.100:2222".into(), hostname: "192.168.1.100".into() },
            HostInfo { index: 0, alias: "web".into(), target: "deploy@10.10.0.11".into(), hostname: "10.10.0.11".into() },
        ];
        let mut l = build(&State { wins: &wins, hosts: &hosts, groups: &groups, cur: 3, panes: 1, split: (1, 1), overview: true });
        let cmds = shown(&l);
        assert_eq!(&cmds[cmds.len() - 2..], &[Cmd::Ssh(3), Cmd::Ssh(0)], "in the order given: the last used first");
        let e = (0..l.total()).find(|&e| l.id(e) == Cmd::Ssh(0).id()).unwrap();
        assert_eq!((l.label(e), l.desc(e), l.mark(e)), ("ssh web", "deploy@10.10.0.11", Mark::Dot(2)));
        l.filter("192.168");
        assert_eq!(shown(&l), [Cmd::Ssh(3)]);
        for q in ["SSH servers", "servidor", "alias"] {
            l.filter(q);
            assert!(shown(&l).contains(&Cmd::Hosts), "{q}");
        }
    }

    #[test]
    fn a_window_shows_its_directory_and_group_and_the_first_nine_have_their_alt_digit() {
        let (wins, groups) = sample();
        let l = build(&state(&wins, &groups));
        let entry = |c: Cmd| (0..l.total()).find(|&e| l.id(e) == c.id()).unwrap();
        let w = entry(Cmd::Window(1));
        assert_eq!((l.label(w), l.desc(w), l.keys(w)), ("servidor", "~/lab/apps/arcton \u{b7} arcton", "Alt+2"));
        let loose = entry(Cmd::Window(3));
        assert_eq!((l.desc(loose), l.keys(loose)), ("~", "Alt+4"), "a window in no group says only where it is");
        assert_eq!(l.mark(w), Mark::Icon(Icon::Prompt));
        let g = entry(Cmd::Group(0));
        assert_eq!((l.label(g), l.desc(g), l.mark(g)), ("arcton", "3 windows", Mark::Dot(1)));
        let many: Vec<WinInfo> = (0..10).map(|i| WinInfo { id: i, title: format!("w{i}"), place: "~".into(), group: None }).collect();
        let l = build(&State { wins: &many, hosts: &[], groups: &[], cur: 0, panes: 1, split: (1, 1), overview: false });
        let tenth = (0..l.total()).find(|&e| l.id(e) == Cmd::Window(9).id()).unwrap();
        assert_eq!(l.keys(tenth), "");
        let one = [GroupItem { id: 0, name: "solo".into(), color: 0, collapsed: false, count: 1, busy: false, label_w: 0 }];
        let l = build(&state(&wins, &one));
        let g = (0..l.total()).find(|&e| l.id(e) == Cmd::Group(0).id()).unwrap();
        assert_eq!(l.desc(g), "1 window");
    }

    #[test]
    fn a_window_or_group_entry_names_its_id_and_not_its_place() {
        let win = |id, title: &str, group| WinInfo { id, title: title.into(), place: "~".into(), group };
        let wins = [win(7, "a", Some(0)), win(2, "b", None)];
        let groups = [GroupItem { id: 5, name: "g".into(), color: 0, collapsed: false, count: 1, busy: false, label_w: 0 }];
        let cmds = shown(&build(&state(&wins, &groups)));
        assert_eq!(&cmds[cmds.len() - 4..], &[Cmd::Window(7), Cmd::Window(2), Cmd::Group(5), Cmd::Fold(5)]);
        assert_eq!(short(7), 7);
        assert_eq!(short((1 << 40) | 9), 9);
    }

    #[test]
    fn the_actions_show_the_shortcuts_that_run_them() {
        let (wins, groups) = sample();
        let l = build(&State { wins: &wins, hosts: &[], groups: &groups, cur: 0, panes: 2, split: (2, 1), overview: true });
        let keys = |c: Cmd| (0..l.total()).find(|&e| l.id(e) == c.id()).map(|e| l.keys(e).to_string()).unwrap();
        assert_eq!(keys(Cmd::NewWindow), "Alt+N");
        assert_eq!(keys(Cmd::NewGroup), "Alt+G");
        assert_eq!(keys(Cmd::Ungroup), "Alt+Shift+G");
        assert_eq!(keys(Cmd::SplitCols), "Alt+\\");
        assert_eq!(keys(Cmd::SplitRows), "Alt+-");
        assert_eq!(keys(Cmd::Overview), "Alt+O");
        assert_eq!(keys(Cmd::TogglePanel), "Alt+B");
        assert_eq!(keys(Cmd::Settings), "Ctrl+,");
        assert_eq!(keys(Cmd::CloseWindow), "Alt+W");
        assert_eq!(keys(Cmd::ClosePane), "Alt+Shift+W");
        assert!(keys(Cmd::NewPane).starts_with("Ctrl+"));
        for p in [TabsPos::Left, TabsPos::Right, TabsPos::Top] {
            assert_eq!(keys(Cmd::Tabs(p)), "", "the panel's place has no shortcut");
        }
    }

    #[test]
    fn typing_finds_windows_by_their_group_and_their_directory() {
        let (wins, groups) = sample();
        assert_eq!(found(&wins, &groups, "servidor")[0], Cmd::Window(1));
        let r = found(&wins, &groups, "apps/arcton");
        assert_eq!(r, [Cmd::Window(0), Cmd::Window(2), Cmd::Window(1)], "by where the query sits in «title directory»");
        let r = found(&wins, &groups, "arcton");
        for c in [Cmd::Window(0), Cmd::Group(0), Cmd::Fold(0)] {
            assert!(r.contains(&c), "{c:?} in {r:?}");
        }
        assert!(!r.contains(&Cmd::Window(3)), "the loose window is not in it");
        assert_eq!(found(&wins, &groups, "PESTANA")[0], Cmd::NewWindow);
        assert_eq!(found(&wins, &groups, "pestaña")[0], Cmd::NewWindow);
    }

    #[test]
    fn a_query_in_either_language_finds_the_commands_by_their_hidden_words() {
        let (wins, groups) = sample();
        let first = |q: &str| found(&wins, &groups, q).first().copied();
        assert_eq!(first("clear"), Some(Cmd::ClearScreen));
        assert_eq!(first("borrar"), Some(Cmd::ClearScreen));
        assert_eq!(first("sidebar"), Some(Cmd::TogglePanel));
        assert_eq!(first("lateral"), Some(Cmd::TogglePanel));
        assert_eq!(first("preferences"), Some(Cmd::Settings));
        assert_eq!(first("opacidad"), Some(Cmd::Settings));
        let r = found(&wins, &groups, "nwt");
        assert!(r.contains(&Cmd::NewWindow), "N-ew W-indow T-ab in order: {r:?}");
        assert!(found(&wins, &groups, "zzzz").is_empty());
        assert_eq!(first("tab"), Some(Cmd::NewWindow));
    }

    #[test]
    fn collapsing_says_expand_once_the_group_is_collapsed() {
        let (wins, mut groups) = sample();
        let label = |groups: &[GroupItem]| {
            let l = build(&state(&wins, groups));
            let e = (0..l.total()).find(|&e| l.id(e) == Cmd::Fold(0).id()).unwrap();
            l.label(e).to_string()
        };
        let open = label(&groups);
        groups[0].collapsed = true;
        let shut = label(&groups);
        assert_ne!(open, shut);
        assert!(open.ends_with("arcton") && shut.ends_with("arcton"), "{open} / {shut}");
    }

    #[test]
    fn the_selection_runs_the_command_the_row_stands_for() {
        let (wins, groups) = sample();
        let mut l = build(&state(&wins, &groups));
        l.filter("servidor");
        let e = l.chosen().unwrap();
        assert_eq!(Cmd::from_id(l.id(e)), Some(Cmd::Window(1)));
    }
}
