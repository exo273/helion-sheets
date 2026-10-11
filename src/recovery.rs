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
}
