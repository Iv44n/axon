use std::path::PathBuf;

/// Fonts directories searched by family name.
pub fn dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let home = super::paths::home().unwrap_or_default();
        vec![
            home.join(".local/share/fonts"),
            home.join(".fonts"),
            PathBuf::from("/usr/local/share/fonts"),
            PathBuf::from("/usr/share/fonts"),
        ]
    }
    #[cfg(windows)]
    {
        // The system's, and the ones installed for this user only.
        let mut dirs = vec![windows_dir()];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
        }
        dirs
    }
}

pub fn monospace() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let home = super::paths::home().unwrap_or_default();
        for f in ["JetBrainsMono[wght].ttf", "CascadiaMonoNF.ttf", "CascadiaMono.ttf"] {
            candidates.push(home.join(".local/share/fonts").join(f));
        }
        for f in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
        ] {
            candidates.push(f.into());
        }
    }
    // Windows: Cascadia Mono where it is (Windows 11, Windows Terminal), else the Consolas every Windows has.
    #[cfg(windows)]
    for dir in dirs() {
        for f in ["JetBrainsMono-Regular.ttf", "CascadiaMono.ttf", "consola.ttf", "lucon.ttf", "cour.ttf"] {
            candidates.push(dir.join(f));
        }
    }
    candidates
}

/// The fonts consulted for a character the primary one lacks, in order, and whether each is only for CJK.
#[cfg(target_os = "linux")]
pub fn fallbacks() -> Vec<(PathBuf, bool)> {
    [
        ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", false),
        ("/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf", false),
        ("/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf", false),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", true),
    ]
    .into_iter()
    .map(|(p, cjk)| (PathBuf::from(p), cjk))
    .collect()
}

/// Windows ships Segoe UI Symbol (arrows, braille, dingbats, the box and block characters Consolas lacks) and a CJK font
/// per language (YaHei: Chinese, Malgun Gothic: Korean, Yu Gothic and MS Gothic: Japanese).
#[cfg(windows)]
pub fn fallbacks() -> Vec<(PathBuf, bool)> {
    let dir = windows_dir();
    [("seguisym.ttf", false), ("lucon.ttf", false), ("msyh.ttc", true), ("malgun.ttf", true), ("YuGothR.ttc", true), ("msgothic.ttc", true)]
        .into_iter()
        .map(|(f, cjk)| (dir.join(f), cjk))
        .collect()
}

/// `%SystemRoot%\Fonts`.
#[cfg(windows)]
fn windows_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")).unwrap_or_else(|| "C:\\Windows".into())).join("Fonts")
}
