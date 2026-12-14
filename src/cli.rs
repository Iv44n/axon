//! The command line: `axon --help`, `--version`, `config`, `shell-init` and `upgrade`. Anything else opens the window.
use crate::{
    config::{self, Config},
    context,
};

const USAGE: &str = "usage: axon [command]

  (none)           open a terminal window
  config           create the settings file if it does not exist, and print where it is
  config path      print where the settings file is
  config show      print the settings in effect (file and environment), and any mistakes in the file
  config edit      create the file if needed and open it in $VISUAL or $EDITOR
  shell-init SHELL print what to add to your shell's rc file (bash, zsh, fish or pwsh) so the prompt chips
                   work in it: eval \"$(axon shell-init bash)\" (axon starts bash with it already)
  upgrade [VER]    install the latest release (or VER) over this axon, where it is installed
  --help, --version

Settings: edit the file, then press Ctrl+Shift+R in a running window to apply it.";

/// Handles the command line. `Some(exit code)` when it was a command and the program should stop;
/// `None` to open the window (any other argument is ignored, as a launcher may pass files or URLs).
pub fn command(args: &[String]) -> Option<i32> {
    match args.first().map(String::as_str)? {
        "--help" | "-h" | "help" => println!("{USAGE}"),
        "--version" | "-V" => println!("axon {}", env!("CARGO_PKG_VERSION")),
        "config" => return Some(config_command(args.get(1).map(String::as_str))),
        "shell-init" => return Some(shell_init(args.get(1).map(String::as_str))),
        "upgrade" => return Some(crate::upgrade::run(&args[1..])),
        _ => return None,
    }
    Some(0)
}

fn shell_init(shell: Option<&str>) -> i32 {
    match shell.and_then(context::shell_init_script) {
        Some(script) => print!("{script}"),
        None => {
            eprintln!("usage: axon shell-init bash|zsh|fish|pwsh\n\nAdd to ~/.bashrc:  eval \"$(axon shell-init bash)\"\n       ~/.zshrc:   eval \"$(axon shell-init zsh)\"\n       config.fish: axon shell-init fish | source\n       PowerShell:  axon shell-init pwsh | Out-String | Invoke-Expression  (axon starts its own PowerShell with it)");
            return 2;
        }
    }
    0
}

fn config_command(sub: Option<&str>) -> i32 {
    let Some(path) = config::path() else {
        eprintln!("axon: cannot tell where the settings go: neither XDG_CONFIG_HOME nor {} is set", if cfg!(windows) { "APPDATA" } else { "HOME" });
        return 1;
    };
    match sub {
        Some("path") => println!("{}", path.display()),
        Some("show") => {
            let mut warnings = Vec::new();
            let mut cfg = match std::fs::read_to_string(&path) {
                Ok(text) => config::parse(&text, &mut warnings),
                Err(_) => Config::default(),
            };
            config::env_overrides(&mut cfg);
            print!("# {}\n{}", path.display(), config::describe(&cfg));
            for w in warnings {
                eprintln!("axon: config: {w}");
            }
        }
        None | Some("init" | "edit") => {
            match config::init_at(&path) {
                Ok(true) => println!("created {}", path.display()),
                Ok(false) => println!("{} already exists, left as it is", path.display()),
                Err(e) => {
                    eprintln!("axon: {}: {e}", path.display());
                    return 1;
                }
            }
            if sub == Some("edit") {
                let editor = ["VISUAL", "EDITOR"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
                // Windows always has Notepad; elsewhere there is nothing to guess.
                let editor = editor.or_else(|| cfg!(windows).then(|| "notepad".to_string()));
                let Some(editor) = editor else {
                    eprintln!("axon: set VISUAL or EDITOR to open the file, or edit it yourself");
                    return 1;
                };
                // The variable may carry arguments ("code --wait").
                let mut parts = editor.split_whitespace();
                let status = std::process::Command::new(parts.next().unwrap_or("vi")).args(parts).arg(&path).status();
                return match status {
                    Ok(s) if s.success() => 0,
                    Ok(s) => s.code().unwrap_or(1),
                    Err(e) => {
                        eprintln!("axon: cannot run {editor:?}: {e}");
                        1
                    }
                };
            }
            if sub.is_none() {
                println!("Edit it, then press Ctrl+Shift+R in axon to apply it (`axon config show` lists what is in effect).");
            }
        }
        Some(other) => {
            eprintln!("axon: unknown config command {other:?}\n\n{USAGE}");
            return 2;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_words_are_commands() {
        let a = |s: &[&str]| command(&s.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&[]), None);
        assert_eq!(a(&["file.txt"]), None);
        assert_eq!(a(&["--version"]), Some(0));
        assert_eq!(a(&["config", "nonsense"]), Some(2));
    }

    #[test]
    fn shell_init_prints_a_script_per_shell_and_refuses_others() {
        for sh in ["bash", "zsh", "fish"] {
            let s = context::shell_init_script(sh).unwrap();
            assert!(s.contains("AXON_CONTEXT") && s.contains("AXON_CHIPS") && s.contains("kubeconfig="), "{sh}");
        }
        assert_eq!(shell_init(Some("bash")), 0);
        assert_eq!(shell_init(Some("tcsh")), 2);
        assert_eq!(shell_init(None), 2);
    }
}
