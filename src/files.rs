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
    async fn save_inner(&self, ask: bool, csv: bool) -> Res<bool> {
        if !self.commit() {
            return Ok(false);
        }
        let path = self.path.borrow().clone().filter(|_| !ask && !csv);
        let ext = if csv { "csv" } else { "xlsx" };
        let path = if let Some(p) = path {
            p
        } else {
            let name = self
                .original
                .as_deref()
                .and_then(|p| p.file_stem()?.to_str())
                .map(|v| format!("{v} - copia"))
                .unwrap_or_else(|| "Libro".into());
            let dialog = gtk::FileDialog::builder()
                .title(if csv {
                    "Exportar hoja activa"
                } else {
                    "Guardar libro"
                })
                .initial_name(format!("{name}.{ext}"))
                .build();
            let Ok(file) = dialog.save_future(Some(&self.win)).await else {
                return Ok(false);
            };
            let mut p = file.path().ok_or("Elige una carpeta local")?;
            if !p.extension().is_some_and(|v| v.eq_ignore_ascii_case(ext)) {
                p.as_mut_os_string().push(format!(".{ext}"));
                if p.exists() {
                    return Err("Ese nombre ya existe. Elige otro.".into());
                }
            }
            p
        };
        if self
            .original
            .as_ref()
            .is_some_and(|p| p.canonicalize().ok() == path.canonicalize().ok() && path.exists())
        {
            return Err("Guarda con otro nombre. El original puede contener funciones que aún no se conservan.".into());
        }
        let file = gio::File::for_path(&path);
        let expected = if self.path.borrow().as_ref() == Some(&path) {
            self.stamp.borrow().clone()
        } else {
            None
        };
        let bytes = if csv {
            let m = self.book.borrow();
            let s = self.sheet.get();
            let (r, c) = dim(&m, s);
            delimited(&m, &area(s, 1, 1, r, c), b';')?
        } else {
            encode(&self.book.borrow())?
        };
        let tag = file
            .replace_contents(
                &bytes,
                expected.as_deref(),
                true,
                gio::FileCreateFlags::PRIVATE,
                gio::Cancellable::NONE,
            )
            .map_err(|e| e.to_string())?;
        if !csv {
            self.path.replace(Some(path));
            self.stamp.replace(tag.map(|v| v.to_string()));
            self.dirty.set(false);
            self.caption();
        }
        self.error(if csv {
            "Hoja exportada a CSV"
        } else {
            "Guardado"
        });
        Ok(true)
    }
    pub fn save(self: &Rc<Self>, ask: bool, csv: bool, close: bool) {
        if self.saving.replace(true) {
            return;
        }
        let u = self.clone();
        glib::spawn_future_local(async move {
            let res = u.save_inner(ask, csv).await;
            u.saving.set(false);
            match res {
                Ok(true) if close => {
                    u.allow_close.set(true);
                    u.win.close()
                }
                Err(e) => u.alert(&e),
                _ => {}
            }
        });
    }
    pub fn closing(self: &Rc<Self>) -> glib::Propagation {
        if self.saving.get() {
            return glib::Propagation::Stop;
        }
        if self.allow_close.get() || (!self.dirty.get() && !self.editing.get()) {
            OPEN.with_borrow_mut(|v| v.retain(|u| u.win != self.win));
            return glib::Propagation::Proceed;
        }
        let u = self.clone();
        glib::spawn_future_local(async move {
            let d = gtk::AlertDialog::builder()
                .message("¿Guardar los cambios del libro?")
                .buttons(["Cancelar", "Descartar", "Guardar"])
                .default_button(2)
                .cancel_button(0)
                .build();
            match d.choose_future(Some(&u.win)).await {
                Ok(1) => {
                    u.allow_close.set(true);
                    u.win.close()
                }
                Ok(2) => u.save(false, false, true),
                _ => {}
            }
        });
        glib::Propagation::Stop
    }
}
