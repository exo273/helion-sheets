use super::*;
use std::{
    io::Write,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{DirBuilderExt, OpenOptionsExt},
    },
    time::Duration,
};

#[derive(Clone, PartialEq)]
pub struct Draft(PathBuf);
impl Draft {
    fn new() -> Self {
        Self(
            data()
                .join("recovery")
                .join(glib::uuid_string_random().as_str()),
        )
    }
    pub fn available(&self) -> bool {
        self.file().is_file()
            && !OPEN.with_borrow(|o| {
                o.iter()
                    .any(|u| u.recovery.draft.borrow().as_ref() == Some(self))
            })
    }
    fn file(&self) -> PathBuf {
        self.0.join("Libro.xlsx")
    }
    pub fn source(&self) -> Option<PathBuf> {
        let raw = fs::read(self.0.join("source")).ok()?;
        (!raw.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_vec(raw)))
    }
    fn prepare(&self, source: Option<PathBuf>, bytes: &[u8]) -> std::io::Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.0)?;
        for (name, data) in [
            (
                "source.tmp",
                source
                    .as_deref()
                    .map(|p| p.as_os_str().as_bytes())
                    .unwrap_or_default(),
            ),
            ("pending", bytes),
        ] {
            let mut file = fs::OpenOptions::new()
                .mode(0o600)
                .create(true)
                .truncate(true)
                .write(true)
                .open(self.0.join(name))?;
            file.write_all(data)?;
            file.sync_all()?;
        }
        Ok(())
    }
    fn publish(&self) -> std::io::Result<()> {
        fs::rename(self.0.join("source.tmp"), self.0.join("source"))?;
        fs::rename(self.0.join("pending"), self.file())
    }
    fn remove(&self) {
        for name in ["Libro.xlsx", "source", "pending", "source.tmp"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
#[derive(Default)]
pub struct Recovery {
    draft: RefCell<Option<Draft>>,
    revision: Cell<u64>,
    saved: Cell<u64>,
    busy: Cell<bool>,
}
impl Recovery {
    pub fn adopt(&self, d: Draft) {
        self.draft.replace(Some(d));
    }
    pub fn clear(&self) {
        if let Some(d) = self.draft.take() {
            d.remove()
        }
        self.saved.set(self.revision.get());
    }
}
impl Ui {
    pub fn modified(&self) {
        self.dirty.set(true);
        self.recovery.revision.set(self.recovery.revision.get() + 1);
    }
}
