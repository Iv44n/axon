use super::*;

impl Hosts {
    pub fn import(&mut self, text: Result<String, String>) {
        self.view = View::Import;
        self.scroll = 0;
        self.focus = Focus::Btn(Btn::Import);
        (self.found, self.issues) = (Vec::new(), Vec::new());
        match text {
            Ok(t) => {
                (self.found, self.issues) = ssh::read_config(&t);
                self.import_text = t;
                self.import_err = None;
            }
            Err(e) => {
                self.import_text.clear();
                self.import_err = Some(e);
            }
        }
    }

    pub fn export(&mut self, text: String, path: String) {
        self.view = View::Export;
        self.scroll = 0;
        self.focus = Focus::Btn(Btn::Copy);
        self.export_text = text;
        self.export_path = path;
    }
}
