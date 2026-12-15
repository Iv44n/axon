use super::*;

pub(super) fn problem_text(p: &Problem) -> String {
    match p {
        Problem::NoAlias => tr(Str::HostsNoAlias).into(),
        Problem::BadAlias => tr(Str::HostsBadAlias).into(),
        Problem::TakenAlias(a) => tr(Str::HostsTaken).replace("{}", a),
        Problem::NoAddress => tr(Str::HostsNoAddress).into(),
        Problem::BadAddress => tr(Str::HostsBadAddress).into(),
        Problem::BadPort => tr(Str::HostsBadPort).into(),
        Problem::LongAlias => tr(Str::HostsLongAlias).into(),
        Problem::SameAs(a) => tr(Str::HostsSameAs).replace("{}", a),
    }
}

pub(super) fn issue_text(i: &Issue) -> String {
    let (s, v) = match &i.kind {
        IssueKind::NoValue(k) => (Str::HostsIssueNoValue, k),
        IssueKind::Repeated(a) => (Str::HostsIssueRepeated, a),
        IssueKind::Outside(k) => (Str::HostsIssueOutside, k),
        IssueKind::BadPort(p) => (Str::HostsIssuePort, p),
        IssueKind::Unknown(k) => (Str::HostsIssueUnknown, k),
    };
    tr(s).replace("{}", v)
}

impl Hosts {
    pub fn edit(&mut self, hosts: &[Host], at: Option<usize>, form: Option<ssh::Form>, touched: bool) {
        let f = form.unwrap_or_else(|| at.and_then(|i| hosts.get(i)).map(ssh::Form::of).unwrap_or_default());
        let user_ph = if self.local.is_empty() { tr(Str::HostsUser).to_lowercase() } else { self.local.clone() };
        self.form = [
            Field::new(0, tr(Str::HostsPastePh)),
            Field::new(32, tr(Str::HostsAliasPh)).with_text_of(&f.alias),
            Field::new(0, "192.168.1.100").with_text_of(&f.hostname),
            Field::new(0, "").with_placeholder(user_ph).with_text_of(&f.user),
            Field::new(5, "22").with_text_of(&f.port),
            Field::new(0, "~/.ssh/id_ed25519").with_text_of(&f.identity),
            Field::new(0, tr(Str::HostsCmdPh)).with_text_of(&f.cmd),
        ];
        self.view = View::Edit;
        self.editing = at.filter(|&i| i < hosts.len());
        self.touched = touched;
        self.note = Note::Hint;
        self.scroll = 0;
        self.focus = Focus::Field(if self.editing.is_none() && f.alias.is_empty() { Fld::Paste } else { Fld::Alias });
        if self.editing.is_none() && !f.alias.is_empty() {
            self.form[Fld::Alias as usize].select_all();
        }
    }

    pub(super) fn form(&self) -> ssh::Form {
        let t = |f: Fld| self.form[f as usize].text().to_string();
        ssh::Form { alias: t(Fld::Alias), hostname: t(Fld::Address), user: t(Fld::User), port: t(Fld::Port), identity: t(Fld::Key), cmd: t(Fld::Cmd) }
    }

    pub(super) fn check(&self, hosts: &[Host]) -> Check {
        ssh::check(&self.form(), hosts, self.editing, &self.local)
    }

    pub(super) fn apply_paste(&mut self, hosts: &[Host]) {
        let t = self.form[Fld::Paste as usize].text().trim().to_string();
        if t.is_empty() {
            self.note = Note::Hint;
            return;
        }
        let Some(mut f) = ssh::pasted(&t) else {
            self.note = Note::Bad;
            return;
        };
        let alias = self.form[Fld::Alias as usize].text().trim().to_string();
        f.alias = if alias.is_empty() { ssh::suggest_alias(&f, hosts, tr(Str::HostsDefaultAlias)) } else { alias };
        for (fld, v) in [(Fld::Alias, &f.alias), (Fld::Address, &f.hostname), (Fld::User, &f.user), (Fld::Port, &f.port), (Fld::Key, &f.identity)] {
            self.form[fld as usize].set(v);
        }
        let user = if f.user.is_empty() { &self.local } else { &f.user };
        let mut read = if user.is_empty() { f.hostname.clone() } else { format!("{user}@{}", f.hostname) };
        if !f.port.is_empty() {
            read.push(':');
            read.push_str(&f.port);
        }
        if !f.identity.is_empty() {
            read.push_str(" \u{b7} ");
            read.push_str(&f.identity);
        }
        self.note = Note::Read(read);
        self.touched = true;
    }

    pub(super) fn stops(&self, hosts: &[Host]) -> Vec<Focus> {
        let mut v = Vec::new();
        match self.view {
            View::List => v.push(Focus::Search),
            View::Edit => {
                let skip_paste = self.editing.is_some();
                v.extend(FIELDS.into_iter().filter(|&f| !(skip_paste && f == Fld::Paste)).map(Focus::Field));
            }
            _ => {}
        }
        v.extend(self.buttons(hosts).0.iter().filter(|b| !b.off).map(|b| Focus::Btn(b.b)));
        v
    }

    pub(super) fn tab(&mut self, d: i32, hosts: &[Host]) -> Effect {
        let stops = self.stops(hosts);
        if stops.is_empty() {
            return Effect::None;
        }
        let at = stops.iter().position(|&s| s == self.focus).map_or(0, |i| (i as i32 + d).rem_euclid(stops.len() as i32) as usize);
        self.focus = stops[at];
        self.ring = true;
        self.reveal_focus(hosts);
        Effect::Redraw
    }

    pub(super) fn field_effect(&self, e: Edit) -> Effect {
        match e {
            Edit::Ignored | Edit::Same => Effect::None,
            Edit::Moved | Edit::Changed => Effect::Redraw,
            Edit::Paste => Effect::Paste,
            Edit::Copy(s) | Edit::Cut(s) => Effect::Clip(s),
        }
    }

    pub(super) fn save(&mut self, hosts: &[Host]) -> Effect {
        if !self.check(hosts).errors.is_empty() {
            self.touched = true;
            self.scroll = self.max_scroll(hosts);
            return Effect::Redraw;
        }
        let mut host = self.form().host();
        if let Some(old) = self.editing.and_then(|i| hosts.get(i)) {
            (host.last, host.uses) = (old.last, old.uses);
        }
        Effect::Save { at: self.editing, host }
    }

    pub(super) fn press_btn(&mut self, b: Btn, hosts: &[Host]) -> Effect {
        let (buttons, _) = self.buttons(hosts);
        let Some(btn) = buttons.iter().find(|x| x.b == b) else { return Effect::None };
        if btn.off {
            return Effect::None;
        }
        match b {
            Btn::More => Effect::Menu(self.rect.0 + btn.rect.0, self.rect.1 + btn.rect.1 - 90),
            Btn::Add => {
                self.edit(hosts, None, None, false);
                Effect::Redraw
            }
            Btn::Delete => self.editing.map_or(Effect::None, Effect::Delete),
            Btn::Duplicate => {
                let mut f = self.form();
                let seed = ssh::Form { hostname: f.alias.clone(), ..ssh::Form::default() };
                f.alias = ssh::suggest_alias(&seed, hosts, tr(Str::HostsDefaultAlias));
                self.edit(hosts, None, Some(f), true);
                Effect::Redraw
            }
            Btn::Cancel | Btn::Back => {
                self.list(hosts);
                Effect::Redraw
            }
            Btn::Save => self.save(hosts),
            Btn::Import => Effect::Import(self.fresh(hosts).map(|f| f.host.clone()).collect()),
            Btn::Copy => Effect::CopyConfig,
        }
    }
}
