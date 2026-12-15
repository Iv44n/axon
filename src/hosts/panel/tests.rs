use super::*;
use crate::{base::i18n, platform::Mods};

fn sample() -> Vec<Host> {
    ssh::sample()
}

fn panel(hosts: &[Host]) -> Hosts {
    let mut p = Hosts::new(hosts, vec![false; hosts.len()]).with_local("ivan");
    p.place((600, 40, 372, 580), false, false, hosts);
    p
}

fn key(sym: u32) -> Key {
    Key { sym, text: String::new(), mods: Mods::default() }
}

fn ctrl(sym: u32) -> Key {
    Key { sym, text: String::new(), mods: Mods { ctrl: true, ..Mods::default() } }
}

fn typed(s: &str) -> Key {
    Key { sym: s.chars().next().map_or(0, |c| c as u32), text: s.into(), mods: Mods::default() }
}

fn type_all(p: &mut Hosts, s: &str, hosts: &[Host]) {
    for c in s.chars() {
        p.key(&typed(&c.to_string()), hosts);
    }
}

fn mid(p: &Hosts, (x, y, w, h): Rect) -> (f32, f32) {
    ((p.rect.0 + x + w / 2) as f32, (p.rect.1 + y + h / 2) as f32)
}

fn render(p: &Hosts, hosts: &[Host]) -> Vec<u32> {
    let (w, h) = (1000, 640);
    let mut fb = vec![0u32; w * h];
    p.draw(&mut fb, w, h, (0, 0), hosts);
    fb
}

#[test]
fn the_reference_measures_come_out_of_the_layout() {
    let hosts = sample();
    let p = panel(&hosts);
    assert_eq!(p.search_rect(), (13, 48, 347, 30), "`.h-search`: 2 px inside the body's 10 px, under a 38 px header");
    assert_eq!(p.row_rect(0), (11, 90, 351, 49));
    assert_eq!(p.row_rect(1).1, 139, "rows follow each other");
    assert_eq!(p.close_rect(), (336, 10, 28, 28));
    let (b, top) = p.buttons(&hosts);
    assert_eq!(top, 580 - 59, "a footer of one row is 59 px with its hairline");
    assert_eq!(b.len(), 2);
    assert_eq!(b[1].rect.0 + b[1].rect.2, 1 + 371 - 18, "flush right, 18 px in");
    assert!(b[0].rect.0 + b[0].rect.2 + BTN_GAP == b[1].rect.0);
    assert_eq!(p.list_bottom(&hosts), top - 8 - TIP_H - 8, "the line of keys is fixed under the list");
}

#[test]
fn the_list_puts_the_last_used_first_and_the_search_filters_it() {
    let mut hosts = sample();
    hosts[3].last = ssh::now() - 3 * 3600;
    let mut p = panel(&hosts);
    assert_eq!(p.shown, [3, 1, 2, 0], "produccion, used, then the others by name");
    type_all(&mut p, "st", &hosts);
    assert_eq!(p.shown, [2]);
    assert_eq!(p.key(&key(sym::ESCAPE), &hosts), Effect::Redraw);
    assert_eq!(p.shown.len(), 4);
    assert_eq!(p.key(&key(sym::ESCAPE), &hosts), Effect::Close);
}

#[test]
fn enter_connects_the_selected_one_and_ctrl_enter_in_a_new_window() {
    let hosts = sample();
    let mut p = panel(&hosts);
    assert_eq!(p.key(&key(sym::RETURN), &hosts), Effect::Connect { host: p.shown[0], window: false });
    p.key(&key(sym::DOWN), &hosts);
    p.key(&key(sym::DOWN), &hosts);
    assert_eq!(p.sel, 2);
    assert_eq!(p.key(&ctrl(sym::RETURN), &hosts), Effect::Connect { host: p.shown[2], window: true });
    p.key(&key(sym::UP), &hosts);
    p.key(&key(sym::UP), &hosts);
    p.key(&key(sym::UP), &hosts);
    assert_eq!(p.sel, 3, "it wraps");
}

#[test]
fn a_click_on_a_row_connects_and_its_buttons_open_a_window_or_the_form() {
    let hosts = sample();
    let mut p = panel(&hosts);
    let (x, y) = mid(&p, p.row_rect(1));
    p.pointer(x, y, &hosts);
    assert_eq!(p.hover, Hit::Row(1));
    assert!(p.acts(1) && p.acts(0), "the row under the pointer and the selected one show their buttons");
    let (tx, ty) = mid(&p, p.tool_rect(1, Tool::Window));
    assert_eq!(p.press(tx, ty, 1, &hosts), Effect::Connect { host: p.shown[1], window: true });
    let (tx, ty) = mid(&p, p.tool_rect(1, Tool::Edit));
    assert_eq!(p.press(tx, ty, 1, &hosts), Effect::Redraw);
    assert_eq!((p.view, p.editing), (View::Edit, Some(p.shown[1])));
    assert_eq!(p.form[Fld::Alias as usize].text(), hosts[p.shown[1]].alias);
    assert_eq!(p.key(&key(sym::ESCAPE), &hosts), Effect::Redraw);
    assert_eq!(p.view, View::List, "Esc goes back");
    let (x, y) = mid(&p, p.row_rect(2));
    assert_eq!(p.press(x, y, 1, &hosts), Effect::Connect { host: p.shown[2], window: false });
}

#[test]
fn a_pasted_command_fills_the_form_and_enter_saves_it_with_the_proposed_name() {
    i18n::set(i18n::Lang::En);
    let hosts = sample();
    let mut p = panel(&hosts);
    let (x, y) = mid(&p, p.buttons(&hosts).0[1].rect);
    assert_eq!(p.press(x, y, 1, &hosts), Effect::Redraw);
    assert_eq!((p.view, p.focus), (View::Edit, Focus::Field(Fld::Paste)));
    assert!(p.buttons(&hosts).0.iter().any(|b| b.b == Btn::Save && b.off), "nothing to save yet");
    assert_eq!(p.key(&ctrl('v' as u32), &hosts), Effect::Paste);
    p.paste("ssh -i ~/.ssh/keys/api.pem root@203.0.113.9 -p 2200", &hosts);
    assert_eq!(p.form().alias, "api");
    assert_eq!(p.note, Note::Read("root@203.0.113.9:2200 \u{b7} ~/.ssh/keys/api.pem".into()));
    let Effect::Save { at: None, host } = p.key(&key(sym::RETURN), &hosts) else { panic!("saves") };
    assert_eq!((host.alias.as_str(), host.hostname.as_str(), host.user.as_str(), host.port), ("api", "203.0.113.9", "root", 2200));
    p.edit(&hosts, None, None, false);
    type_all(&mut p, "hello", &hosts);
    assert_eq!(p.note, Note::Bad);
}

#[test]
fn errors_show_once_touched_and_keep_it_from_saving() {
    let hosts = sample();
    let mut p = panel(&hosts);
    p.edit(&hosts, None, None, false);
    let (blocks, _) = p.blocks(&hosts);
    assert!(!blocks.iter().any(|b| matches!(b, Block::Lines { tone: Tone::Err, .. })), "a new form says nothing wrong");
    p.focus = Focus::Field(Fld::Alias);
    type_all(&mut p, "web", &hosts);
    assert_eq!(p.key(&key(sym::RETURN), &hosts), Effect::Redraw, "taken and no address: not saved");
    let (blocks, _) = p.blocks(&hosts);
    assert_eq!(blocks.iter().filter(|b| matches!(b, Block::Lines { tone: Tone::Err, .. })).count(), 2);
    p.edit(&hosts, Some(0), None, false);
    let (b, _) = p.buttons(&hosts);
    let names: Vec<Btn> = b.iter().map(|b| b.b).collect();
    assert_eq!(names, [Btn::Delete, Btn::Duplicate, Btn::Cancel, Btn::Save]);
    assert_eq!(b[0].rect.0, 1 + 18, "Delete is pushed to the left");
    assert!(b.iter().all(|b| !b.off));
    assert_eq!(p.press_btn(Btn::Delete, &hosts), Effect::Delete(0));
    assert!(matches!(p.press_btn(Btn::Save, &hosts), Effect::Save { at: Some(0), .. }));
    p.press_btn(Btn::Duplicate, &hosts);
    assert_eq!((p.editing, p.form().alias.as_str(), p.form().hostname.as_str()), (None, "web-2", "10.10.0.11"));
}

#[test]
fn tab_goes_through_the_fields_then_the_buttons() {
    let hosts = sample();
    let mut p = panel(&hosts);
    p.edit(&hosts, Some(1), None, false);
    assert_eq!(p.focus, Focus::Field(Fld::Alias), "no paste field when editing");
    let mut seen = vec![p.focus];
    for _ in 0..10 {
        p.key(&key(sym::TAB), &hosts);
        seen.push(p.focus);
    }
    let fields = [Fld::Alias, Fld::Address, Fld::User, Fld::Port, Fld::Key, Fld::Cmd].map(Focus::Field);
    assert_eq!(&seen[..6], &fields);
    assert_eq!(&seen[6..10], &[Btn::Delete, Btn::Duplicate, Btn::Cancel, Btn::Save].map(Focus::Btn));
    assert_eq!(seen[10], Focus::Field(Fld::Alias), "and round again");
}

#[test]
fn the_import_offers_the_servers_axon_has_not_got() {
    let hosts = sample();
    let mut p = panel(&hosts);
    p.import(Ok("Host web\n    HostName 1.1.1.1\nHost new1\n    HostName 2.2.2.2\nHost bad\n    Port x\nHost new2\n    HostName 3.3.3.3\n".into()));
    let (b, _) = p.buttons(&hosts);
    assert_eq!(b[1].label, "Import 2");
    let Effect::Import(new) = p.press_btn(Btn::Import, &hosts) else { panic!() };
    assert_eq!(new.iter().map(|h| h.alias.as_str()).collect::<Vec<_>>(), ["new1", "new2"]);
    p.import(Ok("Host web\n".into()));
    assert!(p.buttons(&hosts).0[1].off, "nothing new");
    p.import(Err("denied".into()));
    assert!(p.buttons(&hosts).0[1].off);
}

#[test]
fn a_narrow_window_puts_the_buttons_two_by_two() {
    let hosts = sample();
    let mut p = panel(&hosts);
    p.place((0, 40, 400, 500), false, true, &hosts);
    p.edit(&hosts, Some(0), None, false);
    let (b, top) = p.buttons(&hosts);
    assert_eq!(b[0].rect.1, b[1].rect.1);
    assert_eq!(b[2].rect.1, b[0].rect.1 + BTN_H + BTN_GAP);
    assert_eq!(b[0].rect.2, b[1].rect.2);
    assert_eq!(500 - top, 1 + 10 + 2 * BTN_H + BTN_GAP + 12);
}

#[test]
fn ago_says_how_long_in_words() {
    i18n::set(i18n::Lang::Es);
    let n = 1_000_000;
    assert_eq!(ago(0, n), "");
    assert_eq!(ago(n - 10, n), "ahora");
    assert_eq!(ago(n - 3 * 60, n), "hace 3 min");
    assert_eq!(ago(n - 3 * 3600, n), "hace 3 h");
    assert_eq!(ago(n - 30 * 3600, n), "ayer");
    assert_eq!(ago(n - 4 * 86400, n), "hace 4 d");
    i18n::set(i18n::Lang::En);
    assert_eq!(ago(n - 3 * 60, n), "3 min ago");
}

#[test]
fn every_view_paints_inside_its_box() {
    let hosts = sample();
    let mut p = panel(&hosts);
    let live: Vec<bool> = (0..hosts.len()).map(|i| i == 0).collect();
    p.sync(&hosts, Some(live));
    let views: [&dyn Fn(&mut Hosts); 4] = [
        &|_| {},
        &|p| p.edit(&ssh::sample(), None, None, true),
        &|p| p.import(Ok("Host a\n    HostName b\nFoo bar\n".into())),
        &|p| p.export(ssh::write_config(&ssh::sample()), "~/.config/axon/ssh_config".into()),
    ];
    for (n, v) in views.iter().enumerate() {
        v(&mut p);
        let fb = render(&p, &hosts);
        let (x0, y0, w, h) = p.rect;
        let mut inside_n = 0;
        for (i, &px) in fb.iter().enumerate() {
            let (x, y) = ((i % 1000) as i32, (i / 1000) as i32);
            if px >> 24 != 0 {
                assert!(x >= x0 && x < x0 + w && y >= y0 && y < y0 + h, "view {n} painted outside at {x},{y}");
                inside_n += 1;
            }
        }
        assert!(inside_n > 2000, "view {n} painted something ({inside_n})");
    }
}
