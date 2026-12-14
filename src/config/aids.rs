use std::path::PathBuf;

/// The debugging aids that start a screen or a state for screenshots and measurements: a run with one of them is not
/// the user's session, so it neither reads nor writes it.
pub const NAMES: [&str; 10] = ["AXON_WINDOWS", "AXON_GROUPS", "AXON_PANES", "AXON_RUNNING", "AXON_SETTINGS", "AXON_OVERVIEW", "AXON_HOSTS", "AXON_LIST_UI", "AXON_DEMO_OVERLAY", "AXON_SELFTEST"];

pub struct Aids {
    pub set: bool,
    pub windows: usize,
    pub groups: bool,
    pub panes: usize,
    pub running: bool,
    pub settings: bool,
    pub overview: bool,
    pub hosts: Option<String>,
    pub list_ui: Option<String>,
    pub demo_overlay: Option<String>,
    pub selftest: Option<PathBuf>,
}

impl Aids {
    pub fn read() -> Aids {
        let on = |k: &str| std::env::var_os(k).is_some();
        let count = |k: &str, max: usize| std::env::var(k).ok().and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).min(max);
        let text = |k: &str| std::env::var(k).ok();
        Aids {
            set: NAMES.iter().any(|k| on(k)),
            windows: count("AXON_WINDOWS", 9),
            groups: on("AXON_GROUPS"),
            panes: count("AXON_PANES", 12),
            running: on("AXON_RUNNING"),
            settings: on("AXON_SETTINGS"),
            overview: on("AXON_OVERVIEW"),
            hosts: text("AXON_HOSTS"),
            list_ui: text("AXON_LIST_UI"),
            demo_overlay: text("AXON_DEMO_OVERLAY"),
            selftest: std::env::var_os("AXON_SELFTEST").filter(|d| !d.is_empty()).map(PathBuf::from),
        }
    }
}
