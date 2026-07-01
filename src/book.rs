pub use ironcalc::base::{cell::CellValue, expressions::types::Area};
use ironcalc::{
    base::{Model, UserModel, expressions::utils::number_to_column},
    export::save_xlsx_to_writer,
    import::load_from_xlsx_bytes,
};
use std::io::Cursor;
pub type Book = UserModel<'static>;
pub type Res<T> = Result<T, String>;
pub const ROWS: i32 = 1048576;
pub const COLS: i32 = 16384;
pub const LIMIT: i64 = 250000;
pub fn col(c: i32) -> String {
    number_to_column(c).unwrap_or_default()
}
pub fn addr(r: i32, c: i32) -> String {
    format!("{}{r}", col(c))
}
pub fn parse(s: &str) -> Option<(i32, i32)> {
    let s = s.trim().to_ascii_uppercase();
    let i = s.find(|c: char| c.is_ascii_digit())?;
    if i == 0 || i > 3 {
        return None;
    }
    let mut c = 0;
    for ch in s[..i].bytes() {
        if !ch.is_ascii_uppercase() {
            return None;
        }
        c = 26 * c + i32::from(ch - b'A' + 1)
    }
    let r = s[i..].parse().ok()?;
    ((1..=ROWS).contains(&r) && (1..=COLS).contains(&c)).then_some((r, c))
}
