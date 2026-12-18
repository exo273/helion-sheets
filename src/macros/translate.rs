//! Translate statements into a line-numbered reading guide. Expressions stay verbatim.
use super::*;
use regex::Regex;
use std::{fmt::Write, sync::LazyLock};

static CELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?ix)^((?:(?:[a-z_]\w*)\s*\.\s*)?(?:(?:WorkSheets|Sheets)\s*\(\s*(?:"(?:[^"]|"")*"|\d+)\s*\)\s*\.\s*)?)"#,
        r#"(?:Range\s*\(\s*"([^"]+)"\s*\)|Cells\s*\(\s*(\d+)\s*,\s*(\d+)\s*\))"#,
        r#"\s*(?:\.\s*([a-z.0-9]+))?\s*(?:=\s*(.+))?$"#
    ))
    .unwrap()
});
static ROUTINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:public|private|friend|static)\s+)*(sub|function)\s+(.+)$").unwrap()
});

fn cell_op(s: &str) -> Option<String> {
    let caps = CELL.captures(s)?;
    let mut target = String::new();
    if let Some(sheet) = caps.get(1)
        && !sheet.as_str().is_empty()
    {
        write!(target, "{} → ", sheet.as_str().trim().trim_end_matches('.')).ok()?
    }
    if let Some(range) = caps.get(2) {
        let clean = range.as_str().replace('$', "");
        let parts = clean.split(':').collect::<Vec<_>>();
        if parts.len() > 2 || parts.iter().any(|v| parse(v).is_none()) {
            return None;
        }
        target.push_str(range.as_str());
    } else {
        let (r, c) = (caps[3].parse().ok()?, caps[4].parse().ok()?);
        if !(1..=ROWS).contains(&r) || !(1..=COLS).contains(&c) {
            return None;
        }
        target.push_str(&addr(r, c))
    }
    let property = caps.get(5).map_or("", |m| m.as_str()).to_ascii_lowercase();
    if let Some(expr) = caps.get(6) {
        let what = match property.as_str() {
            "" | "value" | "value2" => "Valor",
            "formula" | "formulalocal" => "Fórmula",
            "formular1c1" => "Fórmula F1C1",
            "font.bold" => "Negrita",
            "font.italic" => "Cursiva",
            "font.color" => "Color del texto",
            "interior.color" => "Relleno",
            "numberformat" | "numberformatlocal" => "Formato numérico",
            _ => return None,
        };
        Some(format!("{what} en {target} ← {}", expr.as_str()))
    } else {
        let op = match property.as_str() {
            "clearcontents" => "Borrar contenido de",
            "clear" => "Borrar contenido y formato de",
            "clearformats" => "Borrar formato de",
            "select" | "activate" => "Seleccionar",
            "copy" => "Copiar",
            _ => return None,
        };
        Some(format!("{op} {target}"))
    }
}

#[derive(Default)]
pub struct Guide {
    pub text: String,
    pub unknown: usize,
    pub count: usize,
}
