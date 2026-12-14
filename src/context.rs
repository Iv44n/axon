//! What the prompt chips say: the time, the user, the directory the shell is in, the git branch
//! and its changes, the Python and Kubernetes environments. Reading all of it touches the disk,
//! so `gather` is meant for a short-lived thread, never the UI thread; the pieces that decide what
//! the text is are pure functions with their own tests. axon itself never runs `git`.
//!
//! Where each piece comes from:
//! - directory: `/proc/<shell>/cwd`, right without any help from the shell;
//! - branch: `.git/HEAD`, read up the directory tree (worktrees and submodules included);
//! - changes: the shell's hook runs `git diff HEAD --numstat` at each prompt, in the user's own git
//!   environment (so `safe.directory` and the like apply), with the repository's own hooks and filters
//!   off, and reports `files added removed`;
//! - Python and Kubernetes: files (`.python-version`, `~/.pyenv/version`, the kubeconfig's
//!   `current-context`), and the shell's own variables (`CONDA_DEFAULT_ENV`, `VIRTUAL_ENV`,
//!   `PYENV_VERSION`, `KUBECONFIG`), which only the shell knows: `axon shell-init` makes it write them
//!   to the file named by `$AXON_CONTEXT` at every prompt.
use std::path::{Path, PathBuf};

use crate::{config::Chip, os, shell};

/// The longest a chip's text gets, in characters; anything beyond is cut with `…`.
const MAX_CHARS: usize = 40;
/// The text of every chip, indexed by `Chip as usize`. Empty means there is nothing to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub text: [String; Chip::COUNT],
    /// The shell's directory as the kernel reports it, to tell when it changed.
    pub cwd: String,
}

impl Context {
    pub fn get(&self, c: Chip) -> &str {
        &self.text[c as usize]
    }
}

/// What a refresh needs to know, owned so it can move to a thread.
pub struct Probe {
    /// The shell's process id.
    pub pid: u32,
    /// Where the shell says it is (`history::Hook::Dir`), when asking its process would not tell.
    pub cwd: Option<PathBuf>,
    /// The file `axon shell-init` makes the shell write, if the shell was started with one.
    pub report: Option<PathBuf>,
    pub clock24: bool,
}

/// Reads everything. Slow: a thread, not the UI.
pub fn gather(p: &Probe) -> Context {
    let home = os::paths::home();
    let cwd = p.cwd.clone().or_else(|| os::proc::cwd(p.pid)).unwrap_or_default();
    let report = p.report.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| shell::parse_report(&t)).unwrap_or_default();
    let mut c = Context { cwd: cwd.to_string_lossy().into_owned(), ..Context::default() };
    let set = |c: &mut Context, chip: Chip, v: String| c.text[chip as usize] = clean(&v);

    let (h, m) = os::time::local_hm();
    set(&mut c, Chip::Time, clock_text(h, m, p.clock24));
    let user = os::proc::user_name();
    set(&mut c, Chip::User, user.clone());
    let host = os::proc::host_name();
    if !user.is_empty() && !host.trim().is_empty() {
        set(&mut c, Chip::Host, format!("{user}@{}", host.trim()));
    }
    if !cwd.as_os_str().is_empty() {
        set(&mut c, Chip::Dir, tidy_dir(&cwd.to_string_lossy(), home.as_deref().and_then(Path::to_str)));
    }
    let branch = (!cwd.as_os_str().is_empty()).then(|| git_branch(&cwd)).flatten();
    if let Some(b) = &branch {
        set(&mut c, Chip::Branch, b.clone());
    }
    // The shell ran `git diff` itself (see `CHANGES`); it only reports from inside a repository.
    if branch.is_some() {
        c.text[Chip::Changes as usize] = changes_text(parse_changes(&report.changes));
    }
    let env = if report.conda.is_empty() { report.venv.as_str() } else { report.conda.as_str() };
    set(&mut c, Chip::Env, env.to_string());
    let pyenv = if report.pyenv.is_empty() { pyenv_version(&cwd, home.as_deref()) } else { Some(report.pyenv.clone()) };
    if let Some(v) = pyenv.filter(|v| v != "system") {
        set(&mut c, Chip::Pyenv, v);
    }
    let kubeconfig = if report.kubeconfig.is_empty() { None } else { Some(PathBuf::from(&report.kubeconfig)) };
    let kubeconfig = kubeconfig.or_else(|| std::env::var_os("KUBECONFIG").and_then(|v| std::env::split_paths(&v).next())).or_else(|| home.map(|h| h.join(".kube/config")));
    if let Some(ctx) = kubeconfig.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| kube_context(&t)) {
        set(&mut c, Chip::Kube, ctx);
    }
    c
}

// ------------------------------------------------------------------ pure --

/// `03:48 pm`, or `15:48` on a 24-hour clock.
pub fn clock_text(hour: u32, min: u32, clock24: bool) -> String {
    if clock24 {
        return format!("{hour:02}:{min:02}");
    }
    let h12 = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{h12:02}:{min:02} {}", if hour < 12 { "am" } else { "pm" })
}

/// Control characters out, the length capped: a directory or a branch can be named anything.
pub fn clean(s: &str) -> String {
    let mut out: String = s.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_CHARS + 1).collect();
    if out.chars().count() > MAX_CHARS {
        out = out.chars().take(MAX_CHARS - 1).collect();
        out.push('…');
    }
    out
}

/// `/home/me/code/axon/src` -> `~/code/axon/src`; more than three components keep the last three:
/// `…/axon/src/bin`. `home` is the home directory, when known. A Windows path (`C:\Users\me\code`) is told by its
/// backslashes and keeps them, and its drive: `C:\a\b`.
pub fn tidy_dir(path: &str, home: Option<&str>) -> String {
    let sep = if path.contains('\\') && !path.contains('/') { '\\' } else { '/' };
    let is_sep = |c: char| c == '/' || c == '\\';
    let same = os::paths::same_name;
    let under_home = home
        .filter(|h| !h.is_empty() && !h.trim_end_matches(is_sep).is_empty())
        .and_then(|h| path.get(..h.len()).filter(|head| same(head, h)).map(|_| &path[h.len()..]))
        .filter(|rest| rest.is_empty() || rest.starts_with(is_sep));
    let (mut lead, rest) = match under_home {
        Some(rest) => ("~", rest),
        None => ("", path),
    };
    let mut parts: Vec<&str> = rest.split(is_sep).filter(|p| !p.is_empty()).collect();
    if lead.is_empty() && parts.first().is_some_and(|p| p.len() == 2 && p.ends_with(':')) {
        lead = parts.remove(0);
    }
    match (lead, parts.len()) {
        ("", 0) => sep.into(),
        (l, 0) if l.ends_with(':') => format!("{l}{sep}"),
        (l, 0) => l.into(),
        (_, n) if n > 3 => format!("…{sep}{}", parts[n - 3..].join(&sep.to_string())),
        (l, _) => format!("{l}{sep}{}", parts.join(&sep.to_string())),
    }
}

/// The branch of the repository `dir` is in, or a short hash when HEAD is detached.
pub fn git_branch(dir: &Path) -> Option<String> {
    let mut at = Some(dir);
    while let Some(d) = at {
        let dot = d.join(".git");
        if dot.is_dir() {
            return head_name(&dot.join("HEAD"));
        }
        if dot.is_file() {
            // A worktree or a submodule: `gitdir: <path>`.
            let text = std::fs::read_to_string(&dot).ok()?;
            let target = text.trim().strip_prefix("gitdir:")?.trim();
            let gitdir = if Path::new(target).is_absolute() { PathBuf::from(target) } else { d.join(target) };
            return head_name(&gitdir.join("HEAD"));
        }
        at = d.parent();
    }
    None
}

fn head_name(head: &Path) -> Option<String> {
    let text = std::fs::read_to_string(head).ok()?;
    let text = text.trim();
    match text.strip_prefix("ref:") {
        Some(r) => {
            let r = r.trim();
            Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string())
        }
        None => Some(text.chars().take(7).collect()),
    }
}

/// Files, added lines and removed lines from the hook's `files added removed`; zeros when it is not that.
pub fn parse_changes(text: &str) -> (usize, usize, usize) {
    let mut n = text.split_whitespace().map(|w| w.parse::<usize>());
    match (n.next(), n.next(), n.next(), n.next()) {
        (Some(Ok(f)), Some(Ok(a)), Some(Ok(d)), None) => (f, a, d),
        _ => (0, 0, 0),
    }
}

/// `3 • +10 -2`; nothing when nothing changed.
pub fn changes_text((files, add, del): (usize, usize, usize)) -> String {
    if files == 0 { String::new() } else { format!("{files} • +{add} -{del}") }
}

/// The Python version pyenv would pick in `dir`: the nearest `.python-version` up the tree, else
/// `~/.pyenv/version` when pyenv is installed. Only the first word (a file may list several).
pub fn pyenv_version(dir: &Path, home: Option<&Path>) -> Option<String> {
    let first = |t: String| t.split_whitespace().next().map(str::to_string);
    let mut at = Some(dir).filter(|d| !d.as_os_str().is_empty());
    while let Some(d) = at {
        if let Some(v) = std::fs::read_to_string(d.join(".python-version")).ok().and_then(first) {
            return Some(v);
        }
        at = d.parent();
    }
    let root = home?.join(".pyenv");
    root.is_dir().then(|| std::fs::read_to_string(root.join("version")).ok().and_then(first)).flatten()
}

/// The `current-context:` of a kubeconfig.
pub fn kube_context(text: &str) -> Option<String> {
    let line = text.lines().find_map(|l| l.strip_prefix("current-context:"))?;
    let v = line.trim().trim_matches(|c| c == '"' || c == '\'');
    (!v.is_empty()).then(|| v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_has_two_formats() {
        assert_eq!(clock_text(15, 48, false), "03:48 pm");
        assert_eq!(clock_text(15, 48, true), "15:48");
        assert_eq!(clock_text(0, 5, false), "12:05 am");
        assert_eq!(clock_text(12, 0, false), "12:00 pm");
        assert_eq!(clock_text(0, 5, true), "00:05");
    }

    #[test]
    fn paths_lose_the_home_and_keep_the_last_three_parts() {
        let home = Some("/home/ana");
        assert_eq!(tidy_dir("/home/ana", home), "~");
        assert_eq!(tidy_dir("/home/ana/Desktop", home), "~/Desktop");
        assert_eq!(tidy_dir("/home/ana/code/axon/src/bin", home), "…/axon/src/bin");
        assert_eq!(tidy_dir("/home/anabel/x", home), "/home/anabel/x", "a longer name is not the home");
        assert_eq!(tidy_dir("/", home), "/");
        assert_eq!(tidy_dir("/usr/share", home), "/usr/share");
        assert_eq!(tidy_dir("/a/b/c/d", None), "…/b/c/d");
        assert_eq!(tidy_dir("/home/ana/x", Some("/")), "/home/ana/x");
    }

    #[test]
    fn windows_paths_keep_their_backslashes_and_drive() {
        let home = Some("C:\\Users\\Ana");
        assert_eq!(tidy_dir("C:\\Users\\Ana", home), "~");
        assert_eq!(tidy_dir("C:\\Users\\Ana\\Desktop", home), "~\\Desktop");
        assert_eq!(tidy_dir("C:\\Users\\Ana\\code\\axon\\src\\bin", home), "…\\axon\\src\\bin");
        assert_eq!(tidy_dir("C:\\Users\\Anabel\\x", home), "C:\\Users\\Anabel\\x", "a longer name is not the home");
        assert_eq!(tidy_dir("C:\\", home), "C:\\");
        assert_eq!(tidy_dir("C:\\Windows\\System32", home), "C:\\Windows\\System32");
        assert_eq!(tidy_dir("D:\\a\\b\\c\\d", None), "…\\b\\c\\d");
    }

    #[test]
    fn text_is_cleaned_and_capped() {
        assert_eq!(clean("  main\n"), "main");
        assert_eq!(clean("a\x1b[31mb"), "a [31mb");
        let long = "x".repeat(100);
        let c = clean(&long);
        assert_eq!(c.chars().count(), MAX_CHARS);
        assert!(c.ends_with('…'));
        assert_eq!(clean(&"y".repeat(MAX_CHARS)).chars().count(), MAX_CHARS);
    }

    #[test]
    fn the_hooks_changes_are_three_numbers_and_nothing_else_counts() {
        assert_eq!(parse_changes("3 10 2"), (3, 10, 2));
        assert_eq!(parse_changes(" 3 10 2\n"), (3, 10, 2));
        for bad in ["", "x", "1 2", "1 2 3 4", "1 -2 3", "a b c"] {
            assert_eq!(parse_changes(bad), (0, 0, 0), "{bad:?}");
        }
        assert_eq!(changes_text((3, 10, 2)), "3 • +10 -2");
        assert_eq!(changes_text((0, 0, 0)), "");
    }

    #[test]
    fn the_kube_context_is_the_current_one() {
        assert_eq!(kube_context("apiVersion: v1\ncurrent-context: prod-eu\nkind: Config\n").as_deref(), Some("prod-eu"));
        assert_eq!(kube_context("current-context: \"gke_a_b\"\n").as_deref(), Some("gke_a_b"));
        assert_eq!(kube_context("current-context: \"\"\n"), None);
        assert_eq!(kube_context("clusters: []\n"), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("axon-ctx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_branch_is_read_up_the_tree_for_plain_repos_worktrees_and_detached_heads() {
        let d = scratch("git");
        std::fs::create_dir_all(d.join("repo/.git")).unwrap();
        std::fs::create_dir_all(d.join("repo/src/deep")).unwrap();
        std::fs::write(d.join("repo/.git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        assert_eq!(git_branch(&d.join("repo/src/deep")).as_deref(), Some("feature/x"));

        std::fs::write(d.join("repo/.git/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert_eq!(git_branch(&d.join("repo")).as_deref(), Some("0123456"));

        // A worktree: `.git` is a file pointing at the real directory.
        std::fs::create_dir_all(d.join("wt")).unwrap();
        std::fs::create_dir_all(d.join("real")).unwrap();
        std::fs::write(d.join("real/HEAD"), "ref: refs/heads/wt-branch\n").unwrap();
        std::fs::write(d.join("wt/.git"), format!("gitdir: {}\n", d.join("real").display())).unwrap();
        assert_eq!(git_branch(&d.join("wt")).as_deref(), Some("wt-branch"));

        std::fs::create_dir_all(d.join("plain")).unwrap();
        assert_eq!(git_branch(&d.join("plain")), None, "only valid while no repository sits above the scratch dir");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pyenv_reads_the_nearest_python_version_file_then_the_home_default() {
        let d = scratch("py");
        std::fs::create_dir_all(d.join("proj/sub")).unwrap();
        std::fs::write(d.join("proj/.python-version"), "3.11.4\n3.10\n").unwrap();
        assert_eq!(pyenv_version(&d.join("proj/sub"), Some(&d)).as_deref(), Some("3.11.4"));
        // Nothing in the tree: no pyenv, no chip; with ~/.pyenv/version, that.
        std::fs::create_dir_all(d.join("other")).unwrap();
        assert_eq!(pyenv_version(&d.join("other"), Some(&d)), None);
        std::fs::create_dir_all(d.join(".pyenv")).unwrap();
        std::fs::write(d.join(".pyenv/version"), "3.12.1\n").unwrap();
        assert_eq!(pyenv_version(&d.join("other"), Some(&d)).as_deref(), Some("3.12.1"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gather_fills_what_it_can_for_a_process_that_exists() {
        let p = Probe { pid: std::process::id(), cwd: None, report: None, clock24: true };
        let c = gather(&p);
        assert_eq!(c.get(Chip::Time).len(), 5);
        assert!(!c.get(Chip::Dir).is_empty());
        assert!(!c.cwd.is_empty());
        // A process that does not exist has no directory: no directory, branch or changes chips.
        let gone = gather(&Probe { pid: u32::MAX, ..p });
        assert!(gone.get(Chip::Dir).is_empty() && gone.get(Chip::Branch).is_empty());
    }

    /// `cargo test --release -- --ignored print_the_context --nocapture`: what the chips would say here.
    #[test]
    #[ignore = "prints, for a look by hand"]
    fn print_the_context() {
        let p = Probe { pid: std::process::id(), cwd: None, report: None, clock24: false };
        let c = gather(&p);
        for chip in Chip::ALL {
            println!("{:8} {:?}", chip.name(), c.get(chip));
        }
    }
}
