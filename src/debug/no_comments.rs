#![cfg(test)]

use std::path::{Path, PathBuf};

pub struct Source {
    pub path: PathBuf,
    pub text: String,
}

pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn walk(dir: &Path, out: &mut Vec<Source>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).expect("src/ is readable").map(|e| e.expect("a directory entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "wgsl")) {
            let text = std::fs::read_to_string(&path).expect("a source file is UTF-8");
            out.push(Source { path, text });
        }
    }
}

pub fn relative(path: &Path) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let rel = path.strip_prefix(&src).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

#[derive(Debug, PartialEq)]
pub struct Comment {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

pub struct Lexed {
    pub code: String,
    pub comments: Vec<Comment>,
}

pub fn lex(src: &str) -> Lexed {
    let b = src.as_bytes();
    let n = b.len();
    let mut code = b.to_vec();
    let mut comments = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let blank = |code: &mut Vec<u8>, from: usize, to: usize| {
        for c in &mut code[from..to] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let lines_in = |from: usize, to: usize| b[from..to].iter().filter(|&&c| c == b'\n').count();
    while i < n {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c == b'/' && i + 1 < n && (b[i + 1] == b'/' || b[i + 1] == b'*') {
            let end = if b[i + 1] == b'/' {
                b[i..].iter().position(|&c| c == b'\n').map_or(n, |p| i + p)
            } else {
                let mut depth = 0;
                let mut j = i;
                loop {
                    if j + 1 >= n {
                        break n;
                    }
                    if b[j] == b'/' && b[j + 1] == b'*' {
                        depth += 1;
                        j += 2;
                    } else if b[j] == b'*' && b[j + 1] == b'/' {
                        depth -= 1;
                        j += 2;
                        if depth == 0 {
                            break j;
                        }
                    } else {
                        j += 1;
                    }
                }
            };
            comments.push(Comment { line, start: i, end });
            line += lines_in(i, end);
            blank(&mut code, i, end);
            i = end;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let mut j = i;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            let word = &src[i..j];
            if matches!(word, "r" | "br" | "cr") && j < n && (b[j] == b'#' || b[j] == b'"') {
                let mut h = j;
                while h < n && b[h] == b'#' {
                    h += 1;
                }
                if h < n && b[h] == b'"' {
                    let close = format!("\"{}", "#".repeat(h - j));
                    let end = src[h + 1..].find(&close).map_or(n, |p| h + 1 + p + close.len());
                    line += lines_in(i, end);
                    blank(&mut code, h + 1, end.saturating_sub(close.len()));
                    i = end;
                    continue;
                }
            }
            i = j;
        } else if c == b'"' {
            let mut j = i + 1;
            while j < n && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let end = (j + 1).min(n);
            line += lines_in(i, end);
            blank(&mut code, i + 1, j.min(n));
            i = end;
        } else if c == b'\'' {
            if i + 1 < n && b[i + 1] == b'\\' {
                let mut j = i + 3;
                while j < n && b[j] != b'\'' {
                    j += 1;
                }
                blank(&mut code, i + 1, j.min(n));
                i = j + 1;
            } else if let Some(ch) = src[i + 1..].chars().next() {
                let after = i + 1 + ch.len_utf8();
                if after < n && b[after] == b'\'' {
                    blank(&mut code, i + 1, after);
                    i = after + 1;
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    Lexed { code: String::from_utf8(code).expect("only ASCII bytes were blanked"), comments }
}

fn safety_lines(src: &str, comments: &[Comment]) -> Vec<bool> {
    let mut ok = vec![false; comments.len()];
    let mut open = false;
    let mut last_line = 0;
    for (k, c) in comments.iter().enumerate() {
        let text = &src[c.start..c.end];
        let whole_line = src[..c.start].rsplit('\n').next().is_some_and(|before| before.trim().is_empty());
        if text.starts_with("// SAFETY:") && whole_line {
            open = true;
        } else if !(open && whole_line && text.starts_with("//") && !text.starts_with("///") && c.line == last_line + 1) {
            open = false;
        }
        ok[k] = open;
        last_line = c.line;
    }
    ok
}

#[test]
fn the_lexer_tells_comments_from_strings_and_characters() {
    let src = "let a = \"// no\"; // yes\nlet b = r#\"/* no */\"#; let c = '/'; let d = '\\''; /* yes */ let e: &'static str = \"\\\"//\";\n";
    let l = lex(src);
    let found: Vec<&str> = l.comments.iter().map(|c| &src[c.start..c.end]).collect();
    assert_eq!(found, ["// yes", "/* yes */"]);
    assert_eq!(l.comments[1].line, 2);
    assert!(!l.code.contains("no"));
}

#[test]
fn a_safety_line_and_its_continuation_are_the_only_comments_allowed() {
    let src = "fn f() {\n    // SAFETY: a reason\n    // that goes on\n    unsafe { g() }\n    // not this\n}\n";
    let l = lex(src);
    assert_eq!(safety_lines(src, &l.comments), [true, true, false]);
}

#[test]
fn the_source_carries_no_comments() {
    let mut found = Vec::new();
    for s in sources() {
        let l = lex(&s.text);
        let safe = safety_lines(&s.text, &l.comments);
        for (c, ok) in l.comments.iter().zip(safe) {
            if !ok {
                let text: String = s.text[c.start..c.end].chars().take(60).collect();
                found.push(format!("{}:{}: {}", relative(&s.path), c.line, text));
            }
        }
    }
    assert!(found.is_empty(), "comments in the code (ADR 0050: names say what, tests how, ADRs why):\n{}", found.join("\n"));
}
