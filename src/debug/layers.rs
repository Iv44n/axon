#![cfg(test)]

use super::no_comments::{lex, relative, sources};

const RANK: [(&str, u8); 18] = [
    ("os", 0),
    ("base", 1),
    ("config", 2),
    ("platform", 3),
    ("term", 4),
    ("render", 4),
    ("ui", 5),
    ("chips", 6),
    ("workspace", 6),
    ("commands", 6),
    ("settings", 6),
    ("hosts", 6),
    ("update", 6),
    ("app", 7),
    ("x11", 7),
    ("cli", 8),
    ("main", 9),
    ("debug", 10),
];

const PURE_MODELS: [(&str, &str); 2] = [("chips", "hosts::ssh"), ("commands", "workspace::groups")];

const SCAFFOLDING: [(&str, &[&str]); 4] = [
    ("alacritty_terminal", &["term"]),
    ("fontdue", &["render"]),
    ("winit", &["x11"]),
    ("wgpu", &["x11"]),
];

const SYSTEM_AT: [&str; 3] = ["os", "platform", "main"];

const SYSTEM_EXCEPTIONS: [&str; 7] = ["app.rs", "app/events.rs", "app/keys.rs", "app/selftest.rs", "term.rs", "term/session.rs", "update.rs"];

fn rank(layer: &str) -> Option<u8> {
    RANK.iter().find(|(l, _)| *l == layer).map(|&(_, r)| r)
}

fn layer_of(rel: &str) -> &str {
    let first = rel.split('/').next().unwrap_or(rel);
    first.strip_suffix(".rs").unwrap_or(first)
}

fn without_tests(code: &str) -> &str {
    let at = code.match_indices("#[cfg(test)]").find(|&(i, m)| code[i + m.len()..].trim_start().starts_with("mod tests"));
    at.map_or(code, |(i, _)| &code[..i])
}

fn names_a_system(code: &str) -> bool {
    code.match_indices("cfg").any(|(i, _)| {
        let rest = &code[i + 3..];
        let rest = rest.strip_prefix('!').unwrap_or(rest);
        rest.starts_with('(') && {
            let args = &rest[..rest.find(')').unwrap_or(rest.len())];
            ["windows", "unix", "target_os"].iter().any(|k| args.contains(k))
        }
    })
}

fn ident(s: &str) -> &str {
    let end = s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(s.len());
    &s[..end]
}

fn path_head(s: &str) -> (String, String) {
    let s = s.trim_start();
    let layer = ident(s);
    let rest = &s[layer.len()..];
    let module = rest.strip_prefix("::").map(ident).unwrap_or("");
    (layer.to_string(), module.to_string())
}

fn imports(code: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(p) = code[at..].find("crate::") {
        let start = at + p + "crate::".len();
        at = start;
        if code[start..].starts_with('{') {
            let mut depth = 0;
            let mut item = start + 1;
            for (k, c) in code[start..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' | ',' if depth == 1 => {
                        out.push(path_head(&code[item..start + k]));
                        item = start + k + 1;
                        if c == '}' {
                            at = start + k;
                            break;
                        }
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
        } else {
            out.push(path_head(&code[start..]));
        }
    }
    out.retain(|(l, _)| !l.is_empty());
    out
}

fn upward(me: &str, layer: &str, module: &str) -> bool {
    let (Some(a), Some(b)) = (rank(me), rank(layer)) else { return false };
    if me == layer || me == "debug" {
        return false;
    }
    if layer == "debug" {
        return me != "app";
    }
    if (me, layer) == ("term", "render") || (me, layer) == ("render", "term") {
        return true;
    }
    if a == b && a == rank("chips").unwrap_or(0) {
        let path = format!("{layer}::{module}");
        return !PURE_MODELS.iter().any(|&(m, p)| m == me && p == path);
    }
    b > a || (a == b && me != layer)
}

#[test]
fn a_group_of_imports_names_each_layer_it_reaches() {
    let code = "use crate::{base::geom::{Rect, inside}, term::view, ui::overlay::{self, Cx}};\nuse crate::render::soft::Soft;";
    let found: Vec<String> = imports(code).into_iter().map(|(l, m)| format!("{l}::{m}")).collect();
    assert_eq!(found, ["base::geom", "term::view", "ui::overlay", "render::soft"]);
}

#[test]
fn a_layer_sees_only_the_layers_below_it() {
    assert!(!upward("render", "base", "cell"));
    assert!(upward("base", "render", "soft"));
    assert!(upward("term", "render", "soft"));
    assert!(upward("workspace", "settings", "draw"));
    assert!(!upward("chips", "hosts", "ssh"));
    assert!(upward("chips", "hosts", "panel"));
    assert!(!upward("app", "debug", "overlay_demo"));
    assert!(upward("ui", "debug", "design"));
}

#[test]
fn imports_only_point_down() {
    let mut found = Vec::new();
    for s in sources() {
        let rel = relative(&s.path);
        if rel.ends_with("/tests.rs") || s.text.starts_with("#![cfg(test)]") || !rel.ends_with(".rs") {
            continue;
        }
        let me = layer_of(&rel);
        assert!(rank(me).is_some(), "{rel} is in no layer: add it to RANK and ADR 0052");
        let lexed = lex(&s.text);
        for (layer, module) in imports(without_tests(&lexed.code)) {
            if upward(me, &layer, &module) {
                found.push(format!("{rel} ({me}) imports {layer}::{module}"));
            }
        }
    }
    found.sort();
    found.dedup();
    assert!(found.is_empty(), "imports that point up (ADR 0052):\n{}", found.join("\n"));
}

#[test]
fn each_scaffolding_crate_is_named_in_one_layer() {
    let mut found = Vec::new();
    for s in sources() {
        let rel = relative(&s.path);
        let me = layer_of(&rel);
        let lexed = lex(&s.text);
        for (name, layers) in SCAFFOLDING {
            if !layers.contains(&me) && lexed.code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == name) {
                found.push(format!("{rel} names {name} (only {})", layers.join(", ")));
            }
        }
    }
    assert!(found.is_empty(), "scaffolding outside its layer (ADR 0052):\n{}", found.join("\n"));
}

#[test]
fn the_tests_module_is_cut_whatever_the_line_ends() {
    assert_eq!(without_tests("use a;\n#[cfg(test)]\nmod tests {}"), "use a;\n");
    assert_eq!(without_tests("use a;\r\n#[cfg(test)]\r\nmod tests;"), "use a;\r\n");
    assert_eq!(without_tests("#[cfg(test)]\nfn only_in_tests() {}"), "#[cfg(test)]\nfn only_in_tests() {}");
}

#[test]
fn a_cfg_names_a_system_only_at_the_edges() {
    assert!(names_a_system("#[cfg(not(windows))]\nfn f() {}") && names_a_system("if cfg!(unix) {}"));
    assert!(!names_a_system("#[cfg(test)]\nmod tests;") && !names_a_system("fn cfg_of() {}"));
}

#[test]
fn the_system_is_named_only_at_the_edges() {
    let mut found = Vec::new();
    for s in sources() {
        let rel = relative(&s.path);
        if rel.ends_with("/tests.rs") || s.text.starts_with("#![cfg(test)]") || !rel.ends_with(".rs") || SYSTEM_AT.contains(&layer_of(&rel)) {
            continue;
        }
        let named = names_a_system(without_tests(&lex(&s.text).code));
        match (named, SYSTEM_EXCEPTIONS.contains(&rel.as_str())) {
            (true, false) => found.push(format!("{rel} names a system: ask os or platform instead")),
            (false, true) => found.push(format!("{rel} no longer names a system: take it off SYSTEM_EXCEPTIONS")),
            _ => {}
        }
    }
    assert!(found.is_empty(), "#[cfg] on the system outside os, platform and main.rs (ADR 0052):\n{}", found.join("\n"));
}
