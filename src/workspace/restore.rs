use std::path::{Path, PathBuf};

use crate::{
    workspace::groups::COLORS,
    base::panes::{Axis, Kind, MAX_TRACKS, Tracks},
};

const HEADER: &str = "axon-session 1";

pub const MAX_WINS: usize = 32;

const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SavedWin {
    pub dir: String,
    pub name: String,
    pub group: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedGroup {
    pub name: String,
    pub color: u8,
    pub collapsed: bool,
    pub kind: Kind,
    pub tracks: Tracks,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Saved {
    pub owner: u32,
    pub cur: usize,
    pub groups: Vec<SavedGroup>,
    pub wins: Vec<SavedWin>,
}

pub fn path() -> Option<PathBuf> {
    path_in(std::env::var_os("AXON_SESSION"))
}

fn path_in(var: Option<std::ffi::OsString>) -> Option<PathBuf> {
    match var {
        Some(v) if v == "off" || v == "0" => return None,
        Some(v) if !v.is_empty() => return Some(PathBuf::from(v)),
        _ => {}
    }
    crate::os::paths::state_file("session")
}

fn layout_name(k: Kind) -> &'static str {
    match k {
        Kind::Single => "single",
        Kind::Cols => "cols",
        Kind::Rows => "rows",
        Kind::Grid => "grid",
    }
}

fn layout_of(name: &str) -> Kind {
    match name {
        "cols" => Kind::Cols,
        "rows" => Kind::Rows,
        "grid" => Kind::Grid,
        _ => Kind::Single,
    }
}

const AXES: [(Axis, &str); 2] = [(Axis::Cols, "cols="), (Axis::Rows, "rows=")];

fn write_tracks(t: &Tracks, out: &mut String) {
    use std::fmt::Write;
    for (a, name) in AXES {
        let n = t.n[a as usize] as usize;
        if t.sized(a, n) {
            out.push(' ');
            out.push_str(name);
            for (k, w) in t.weights(a, n).iter().enumerate() {
                let _ = write!(out, "{}{w}", if k == 0 { "" } else { "," });
            }
        }
    }
}

fn read_tracks<'a>(f: impl Iterator<Item = &'a str>) -> Tracks {
    let mut t = Tracks::EVEN;
    for field in f {
        let Some((a, list)) = AXES.iter().find_map(|&(a, name)| field.strip_prefix(name).map(|l| (a, l))) else { continue };
        let mut w = [0u16; MAX_TRACKS];
        let mut n = 0;
        for v in list.split(',') {
            match v.parse::<u16>() {
                Ok(x) if x > 0 && n < MAX_TRACKS => (w[n], n) = (x, n + 1),
                _ => {
                    n = 0;
                    break;
                }
            }
        }
        if n >= 2 {
            (t.n[a as usize], t.w[a as usize]) = (n as u8, w);
        }
    }
    t
}

fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

pub fn encode(s: &Saved) -> String {
    use std::fmt::Write;
    let mut out = format!("{HEADER}\nowner {}\ncur {}\n", s.owner, s.cur);
    for g in &s.groups {
        let _ = write!(out, "group {} {} {}", g.color, g.collapsed as u8, layout_name(g.kind));
        write_tracks(&g.tracks, &mut out);
        out.push('\t');
        escape(&g.name, &mut out);
        out.push('\n');
    }
    for w in &s.wins {
        match w.group {
            Some(g) => {
                let _ = write!(out, "win {g}\t");
            }
            None => out.push_str("win -\t"),
        }
        escape(&w.dir, &mut out);
        out.push('\t');
        escape(&w.name, &mut out);
        out.push('\n');
    }
    out
}

pub fn decode(text: &str) -> Option<Saved> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let mut s = Saved::default();
    for line in lines {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "owner" => s.owner = rest.trim().parse().unwrap_or(0),
            "cur" => s.cur = rest.trim().parse().unwrap_or(0),
            "group" => {
                let (head, name) = rest.split_once('\t').unwrap_or((rest, ""));
                let mut f = head.split(' ');
                let color: usize = f.next().and_then(|c| c.parse().ok()).unwrap_or(0);
                let (collapsed, kind) = (f.next() == Some("1"), layout_of(f.next().unwrap_or("")));
                s.groups.push(SavedGroup { name: unescape(name), color: (color % COLORS) as u8, collapsed, kind, tracks: read_tracks(f) });
            }
            "win" if s.wins.len() < MAX_WINS => {
                let mut f = rest.split('\t');
                let group = f.next().and_then(|g| g.parse().ok());
                s.wins.push(SavedWin { group, dir: unescape(f.next().unwrap_or("")), name: unescape(f.next().unwrap_or("")) });
            }
            _ => {}
        }
    }
    if s.wins.is_empty() {
        return None;
    }
    for w in &mut s.wins {
        w.group = w.group.filter(|&g| g < s.groups.len());
    }
    s.cur = s.cur.min(s.wins.len() - 1);
    Some(s)
}

pub fn load() -> Option<Saved> {
    load_from(&path()?)
}

fn load_from(path: &Path) -> Option<Saved> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_BYTES {
        return None;
    }
    decode(&std::fs::read_to_string(path).ok()?)
}

pub fn save(s: &Saved) -> std::io::Result<()> {
    match path() {
        Some(path) => save_to(&path, s),
        None => Ok(()),
    }
}

fn save_to(path: &Path, s: &Saved) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, encode(s))?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

pub fn claims(owner: u32, me: u32, alive: impl Fn(u32) -> bool) -> bool {
    owner == 0 || owner == me || !alive(owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resized() -> Tracks {
        let mut t = Tracks { n: [2, 3], ..Tracks::EVEN };
        t.w[0][..2].copy_from_slice(&[612, 400]);
        t.w[1][..3].copy_from_slice(&[100, 250, 120]);
        t
    }

    fn sample() -> Saved {
        Saved {
            owner: 4242,
            cur: 2,
            groups: vec![
                SavedGroup { name: "axon".into(), color: 3, collapsed: false, kind: Kind::Grid, tracks: resized() },
                SavedGroup { name: "docs and notes".into(), color: 0, collapsed: true, kind: Kind::Single, tracks: Tracks::EVEN },
            ],
            wins: vec![
                SavedWin { dir: "/home/ana/lab/axon".into(), name: String::new(), group: Some(0) },
                SavedWin { dir: "/home/ana/lab/axon/src".into(), name: "src".into(), group: Some(0) },
                SavedWin { dir: "/home/ana/notes".into(), name: String::new(), group: Some(1) },
                SavedWin { dir: "/tmp".into(), name: "scratch".into(), group: None },
            ],
        }
    }

    #[test]
    fn a_session_is_what_it_was_after_a_round_trip() {
        assert_eq!(decode(&encode(&sample())), Some(sample()));
    }

    #[test]
    fn names_and_folders_with_odd_characters_survive() {
        let mut s = sample();
        s.wins[0].dir = "/home/ana/with\ttab/and\nnewline/back\\slash\r".into();
        s.wins[1].name = "a \\t literal and\ttab".into();
        s.groups[0].name = "multi\nline".into();
        let text = encode(&s);
        assert_eq!(text.lines().count(), 1 + 2 + 2 + 4, "every record stays on its own line");
        assert_eq!(decode(&text), Some(s));
    }

    #[test]
    fn a_file_that_is_not_a_session_is_refused() {
        assert_eq!(decode(""), None);
        assert_eq!(decode("hello\n"), None);
        assert_eq!(decode("axon-session 2\nwin -\t/tmp\t\n"), None, "another format");
        assert_eq!(decode("axon-session 1\nowner 1\ncur 0\n"), None, "no windows");
        assert_eq!(decode("win -\t/tmp\t\n"), None, "no header");
    }

    #[test]
    fn what_is_wrong_in_a_good_file_is_put_right() {
        let s = decode("axon-session 1\ncur 99\ngroup 11 1 grid\tg\nwin 7\t/a\t\nwin 0\t/b\t\nwin x\t/c\nfuture thing\nwin\n").unwrap();
        assert_eq!(s.cur, 3, "the window on screen exists");
        assert_eq!(s.groups[0].color, 3, "a colour wraps");
        assert_eq!(s.groups[0].kind, Kind::Grid);
        assert_eq!(s.wins.iter().map(|w| w.group).collect::<Vec<_>>(), [None, Some(0), None, None], "a group that does not exist is none");
        assert_eq!(s.wins.len(), 4, "the unknown line is ignored, the bare `win` is an empty window");
        assert_eq!(s.owner, 0);
        let many: String = std::iter::once("axon-session 1\n".to_string()).chain((0..100).map(|i| format!("win -\t/d{i}\t\n"))).collect();
        assert_eq!(decode(&many).unwrap().wins.len(), MAX_WINS);
    }

    #[test]
    fn the_sizes_of_a_split_are_extra_fields_an_older_axon_skips() {
        let text = encode(&sample());
        assert!(text.contains("group 3 0 grid cols=612,400 rows=100,250,120\taxon\n"), "{text}");
        assert!(text.contains("group 0 1 single\tdocs and notes\n"), "an even split writes nothing");
        let old = decode("axon-session 1\ngroup 1 0 cols\tg\nwin 0\t/a\t\n").unwrap();
        assert_eq!(old.groups[0].tracks, Tracks::EVEN);
        let head = text.lines().find(|l| l.starts_with("group 3")).unwrap().split_once('\t').unwrap().0;
        assert_eq!(head.split(' ').take(4).collect::<Vec<_>>(), ["group", "3", "0", "grid"]);
        for bad in ["cols=1", "cols=0,5", "cols=a,b", "cols=", "cols=70000,1", "cols=1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17"] {
            let s = decode(&format!("axon-session 1\ngroup 1 0 cols {bad}\tg\nwin 0\t/a\t\n")).unwrap();
            assert_eq!(s.groups[0].tracks, Tracks::EVEN, "{bad}");
        }
        let s = decode("axon-session 1\ngroup 1 0 grid later=9 rows=5,7 cols=x\tg\nwin 0\t/a\t\n").unwrap();
        assert!(s.groups[0].tracks.sized(Axis::Rows, 2) && !s.groups[0].tracks.sized(Axis::Cols, 2));
        assert_eq!(s.groups[0].tracks.weights(Axis::Rows, 2), [5, 7]);
    }

    #[test]
    fn a_second_axon_leaves_a_running_ones_session_alone() {
        let alive = |p: u32| p == 100;
        assert!(claims(0, 7, alive), "nobody owned it");
        assert!(claims(7, 7, alive), "it is mine");
        assert!(claims(55, 7, alive), "its owner is gone");
        assert!(!claims(100, 7, alive), "its owner runs");
    }

    #[test]
    fn the_file_is_written_whole_and_read_back() {
        let dir = std::env::temp_dir().join(format!("axon-restore-test-{}", std::process::id()));
        let file = dir.join("nested").join("session");
        assert_eq!(path_in(Some(file.clone().into())), Some(file.clone()), "AXON_SESSION names the file");
        assert_eq!(load_from(&file), None, "nothing yet");
        save_to(&file, &sample()).unwrap();
        assert_eq!(load_from(&file), Some(sample()));
        let mut s = sample();
        s.wins.truncate(1);
        s.groups.clear();
        s.wins[0].group = None;
        save_to(&file, &s).unwrap();
        assert_eq!(load_from(&file), Some(Saved { cur: 0, ..s }), "saving again replaces it");
        assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "no temporary file is left");
        assert_eq!(path_in(Some("off".into())), None, "off keeps nothing");
        assert_eq!(path_in(Some("0".into())), None, "nor does 0");
        let _ = std::fs::remove_dir_all(dir);
    }
}
