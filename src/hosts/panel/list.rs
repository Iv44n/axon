use super::*;

pub fn ago(last: u64, now: u64) -> String {
    if last == 0 {
        return String::new();
    }
    let m = (now.saturating_sub(last) as f64 / 60.0).round() as u64;
    if m < 1 {
        return tr(Str::HostsNow).to_string();
    }
    if m < 60 {
        return tr(Str::HostsMinAgo).replace("{}", &m.to_string());
    }
    let h = (m as f64 / 60.0).round() as u64;
    if h < 24 {
        return tr(Str::HostsHoursAgo).replace("{}", &h.to_string());
    }
    let d = (h as f64 / 24.0).round() as u64;
    if d == 1 { tr(Str::HostsYesterday).to_string() } else { tr(Str::HostsDaysAgo).replace("{}", &d.to_string()) }
}

pub(super) fn count(n: usize, one: Str, many: Str) -> String {
    if n == 1 { tr(one).to_string() } else { tr(many).replace("{}", &n.to_string()) }
}

impl Hosts {
    #[cfg(test)]
    pub fn over(&mut self, h: Hit) {
        self.hover = h;
    }

    #[cfg(test)]
    pub fn search(&mut self, q: &str, hosts: &[Host]) {
        self.query.set(q);
        self.sync(hosts, None);
    }

    #[cfg(test)]
    pub fn scroll_to_end(&mut self, hosts: &[Host]) {
        self.scroll = self.max_scroll(hosts);
    }

    pub fn sync(&mut self, hosts: &[Host], live: Option<Vec<bool>>) {
        if let Some(l) = live {
            self.live = l;
        }
        let was = self.shown.get(self.sel).copied();
        self.shown = ssh::filter(hosts, &ssh::by_recent(hosts), self.query.text());
        self.sel = was.and_then(|h| self.shown.iter().position(|&i| i == h)).unwrap_or(0).min(self.shown.len().saturating_sub(1));
        if let Some(e) = self.editing
            && e >= hosts.len()
        {
            self.editing = None;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll(hosts));
    }

    pub fn is_live(&self, host: usize) -> bool {
        self.live.get(host).copied().unwrap_or(false)
    }

    pub fn list(&mut self, hosts: &[Host]) {
        self.view = View::List;
        self.focus = Focus::Search;
        self.scroll = 0;
        self.sync(hosts, None);
    }

    pub(super) fn fresh<'a>(&'a self, hosts: &'a [Host]) -> impl Iterator<Item = &'a Found> + 'a {
        self.found.iter().filter(move |f| !f.bad && !hosts.iter().any(|h| h.alias.eq_ignore_ascii_case(&f.host.alias)))
    }
}
