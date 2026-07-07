use super::*;
pub fn open(app: &adw::Application, path: PathBuf) {
    let other = OPEN.with_borrow(|v| {
        v.iter()
            .find(|u| u.path.borrow().as_ref() == Some(&path))
            .cloned()
    });
    if let Some(u) = other {
        u.win.present();
        return;
    }
    let x = fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            match path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "xlsx" => decode(&bytes),
                "csv" | "tsv" => csv_book(&bytes),
                _ => Err("Elige un archivo XLSX, CSV o TSV.".into()),
            }
        });
    match x {
        Ok(m) => {
            build(app, m, Some(path));
        }
        Err(e) => {
            let u = build(app, empty(), None);
            u.alert(&e)
        }
    }
}
impl Ui {
    pub fn app(&self) -> adw::Application {
        self.win.application().unwrap().downcast().unwrap()
    }
    pub fn alert(&self, msg: &str) {
        gtk::AlertDialog::builder()
            .message("Helion Sheets")
            .detail(msg)
            .build()
            .show(Some(&self.win))
    }
    pub fn open(self: &Rc<Self>) {
        let u = self.clone();
        glib::spawn_future_local(async move {
            let f = gtk::FileFilter::new();
            f.set_name(Some("Excel y archivos delimitados"));
            for ext in ["xlsx", "csv", "tsv"] {
                f.add_suffix(ext)
            }
            let d = gtk::FileDialog::builder()
                .title("Abrir libro")
                .default_filter(&f)
                .build();
            if let Ok(file) = d.open_future(Some(&u.win)).await
                && let Some(p) = file.path()
            {
                open(&u.app(), p)
            }
        });
    }
}
