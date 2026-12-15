#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Antigravity,
}

impl Agent {
    #[cfg(test)]
    pub const ALL: [Agent; 3] = [Agent::Claude, Agent::Codex, Agent::Antigravity];

    pub fn of(word: &str) -> Option<Agent> {
        let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
        let name = name.rsplit_once('.').filter(|(_, ext)| matches!(*ext, "exe" | "cmd" | "bat" | "ps1")).map_or(name, |(stem, _)| stem);
        match name.to_ascii_lowercase().as_str() {
            "claude" => Some(Agent::Claude),
            "codex" | "chatgpt" => Some(Agent::Codex),
            "agy" | "antigravity" => Some(Agent::Antigravity),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude",
            Agent::Codex => "Codex",
            Agent::Antigravity => "Antigravity",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Unknown,
    Working,
    Waiting,
}

impl State {
    pub fn of_title(t: &str) -> State {
        match t.chars().next() {
            Some('\u{2733}') => State::Waiting,
            Some('\u{25d0}' | '\u{25d1}') => State::Working,
            _ => State::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commands_that_start_each_agent_are_known() {
        assert_eq!(Agent::of("claude"), Some(Agent::Claude));
        assert_eq!(Agent::of("codex"), Some(Agent::Codex));
        assert_eq!(Agent::of("chatgpt"), Some(Agent::Codex));
        assert_eq!(Agent::of("agy"), Some(Agent::Antigravity));
        assert_eq!(Agent::of("antigravity"), Some(Agent::Antigravity));
    }

    #[test]
    fn case_directories_and_windows_endings_do_not_matter() {
        assert_eq!(Agent::of("Claude"), Some(Agent::Claude));
        assert_eq!(Agent::of("/home/ana/.local/bin/claude"), Some(Agent::Claude));
        assert_eq!(Agent::of("claude.exe"), Some(Agent::Claude));
        assert_eq!(Agent::of(r"C:\Users\ana\AppData\Roaming\npm\codex.cmd"), Some(Agent::Codex));
        assert_eq!(Agent::of("agy.ps1"), Some(Agent::Antigravity));
    }

    #[test]
    fn other_commands_are_not_agents() {
        for w in ["", "cargo", "vim", "claudette", "claude-code-router", "xclaude", "agyx", "codex.txt", "bash"] {
            assert_eq!(Agent::of(w), None, "{w:?}");
        }
    }

    #[test]
    fn claude_codes_title_mark_says_whether_it_works_or_waits() {
        assert_eq!(State::of_title("✳ Fix the icons"), State::Waiting);
        assert_eq!(State::of_title("✳ Claude Code"), State::Waiting);
        assert_eq!(State::of_title("◐ Fix the icons"), State::Working);
        assert_eq!(State::of_title("◑ Fix the icons"), State::Working);
        for t in ["", "Fix the icons", "vim main.rs", "* notes", "> task", "⠂ build"] {
            assert_eq!(State::of_title(t), State::Unknown, "{t:?}");
        }
    }

    #[test]
    fn every_agent_has_a_name() {
        for a in Agent::ALL {
            assert!(!a.name().is_empty());
        }
    }
}
