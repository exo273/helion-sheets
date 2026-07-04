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
pub fn empty() -> Book {
    Book::new_empty("Libro", "es", "UTC", "es").unwrap()
}
pub fn value(m: &Book, s: u32, r: i32, c: i32) -> String {
    m.get_formatted_cell_value(s, r, c).unwrap_or_default()
}
pub fn dim(m: &Book, s: u32) -> (i32, i32) {
    let v = m.get_model().workbook.worksheets[s as usize].dimension();
    (v.max_row.max(1), v.max_column.max(1))
}
pub fn area(s: u32, r: i32, c: i32, h: i32, w: i32) -> Area {
    Area {
        sheet: s,
        row: r,
        column: c,
        height: h,
        width: w,
    }
}
pub fn check(a: &Area) -> Res<()> {
    if i64::from(a.width) * i64::from(a.height) > LIMIT
        || a.width <= 0
        || a.height <= 0
        || a.width > COLS - a.column + 1
        || a.height > ROWS - a.row + 1
    {
        return Err("Selección demasiado grande o fuera de la hoja".into());
    }
    Ok(())
}
pub fn encode(m: &Book) -> Res<Vec<u8>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        save_xlsx_to_writer(m.get_model(), Cursor::new(Vec::new()))
            .map(|c| c.into_inner())
            .map_err(|e| e.to_string())
    }))
    .map_err(|_| "No se pudo generar el archivo XLSX")?
}
pub fn decode(data: &[u8]) -> Res<Book> {
    std::panic::catch_unwind(|| -> Res<Book> {
        let wb = load_from_xlsx_bytes(data, "Libro", "es", "UTC").map_err(|e| e.to_string())?;
        if wb.worksheets.is_empty() {
            return Err("Libro sin hojas".into());
        }
        let mut m = Book::from_model(Model::from_workbook(wb, "es")?);
        m.evaluate();
        Ok(m)
    })
    .map_err(|_| "No se pudo interpretar este libro")?
}
pub fn paste(m: &mut Book, s: u32, r: i32, c: i32, src: &str, delimiter: u8) -> Res<(i32, i32)> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(src.trim_start_matches('\u{feff}').as_bytes());
    let mut rows = vec![];
    let mut width = 0;
    for record in reader.records() {
        let v = record.map_err(|e| e.to_string())?;
        width = width.max(v.len());
        rows.push(v);
        check(&area(s, r, c, rows.len() as i32, width as i32))?;
    }
    let h = rows.len() as i32;
    let w = width as i32;
    if h == 0 {
        return Err("No hay datos para pegar".into());
    }
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b'\t')
        .from_writer(vec![]);
    for row in rows {
        writer
            .write_record((0..width).map(|i| row.get(i).unwrap_or("")))
            .map_err(|e| e.to_string())?;
    }
    let data = String::from_utf8(writer.into_inner().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    m.set_selected_sheet(s)?;
    m.set_selected_cell(r, c)?;
    m.paste_csv_string(&area(s, r, c, h, w), &data)?;
    Ok((r + h - 1, c + w - 1))
}
pub fn csv_book(data: &[u8]) -> Res<Book> {
    let src = std::str::from_utf8(data).map_err(|_| "Convierte el CSV a UTF-8")?;
    let first = src.lines().next().unwrap_or("");
    let sep = [';', ',', '\t']
        .into_iter()
        .max_by_key(|ch| first.matches(*ch).count())
        .unwrap();
    let mut m = empty();
    paste(&mut m, 0, 1, 1, src, sep as u8)?;
    decode(&encode(&m)?)
}
pub fn delimited(m: &Book, a: &Area, delimiter: u8) -> Res<Vec<u8>> {
    check(a)?;
    let mut w = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(vec![]);
    for r in a.row..a.row + a.height {
        w.write_record((a.column..a.column + a.width).map(|c| value(m, a.sheet, r, c)))
            .map_err(|e| e.to_string())?;
    }
    w.into_inner().map_err(|e| e.to_string())
}
