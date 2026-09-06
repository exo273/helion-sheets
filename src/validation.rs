// IronCalc handles the workbook. Supplement worksheet XML with range rules and value filters.
use super::*;
use crate::records::{Block, Filter, Rule};
use roxmltree::Document;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn span(b: Block) -> String {
    format!("{}:{}", addr(b.top, b.left), addr(b.bottom, b.right))
}
fn block(t: &str) -> Option<Block> {
    let t = t.replace('$', "");
    let (a, b) = t.split_once(':').unwrap_or((&t, &t));
    let (top, left) = parse(a)?;
    let (bottom, right) = parse(b)?;
    (top <= bottom && left <= right).then_some(Block {
        top,
        left,
        bottom,
        right,
    })
}
fn patch(m: &Book, s: u32, mut text: String) -> String {
    let Some(d) = m.settings(s) else { return text };
    if let Some(f) = &d.filter {
        let mut filter = format!("<autoFilter ref=\"{}\">", span(f.block));
        for (&c, set) in &f.keep {
            filter += &format!(
                "<filterColumn colId=\"{}\"><filters blank=\"{}\">",
                c - f.block.left,
                u8::from(set.contains(""))
            );
            // Excel stores numbers without the localized currency and decimal formatting.
            let mut raw = std::collections::BTreeSet::new();
            for r in f.block.top + 1..=f.block.bottom {
                let displayed = value(m, s, r, c);
                if set.contains(&displayed) && !displayed.is_empty() {
                    raw.insert(match m.get_model().get_cell_value_by_index(s, r, c) {
                        Ok(CellValue::Number(v)) => v.to_string(),
                        _ => displayed,
                    });
                }
            }
            if raw.is_empty() {
                raw.extend(set.iter().cloned());
            }
            for v in raw.iter().filter(|t| !t.is_empty()) {
                filter += &format!("<filter val=\"{}\"/>", xml(v))
            }
            filter += "</filters></filterColumn>";
        }
        filter += "</autoFilter>";
        text = text.replacen("</sheetData>", &format!("</sheetData>{filter}"), 1);
        if !f.keep.is_empty() {
            let mut result = String::new();
            let mut rest = text.as_str();
            while let Some((before, after)) = rest.split_once("<row r=\"") {
                result += before;
                result += "<row r=\"";
                rest = after;
                if let Some((n, tail)) = after.split_once('"')
                    && let Ok(r) = n.parse::<i32>()
                    && r > f.block.top
                    && r <= f.block.bottom
                    && !tail.split('>').next().unwrap_or("").contains("hidden=")
                    && f.keep.iter().any(|(&c, v)| !v.contains(&value(m, s, r, c)))
                {
                    result += n;
                    result += "\" hidden=\"1\"";
                    rest = tail;
                }
            }
            result += rest;
            text = result;
        }
    }
    if !d.rules.is_empty() {
        let mut rules = format!("<dataValidations count=\"{}\">", d.rules.len());
        for (b, v) in &d.rules {
            let (kind, formula) = match v {
                Rule::List(items) => (
                    "list",
                    format!("<formula1>\"{}\"</formula1>", xml(&items.join(","))),
                ),
                Rule::Between(whole, a, b) => (
                    if *whole { "whole" } else { "decimal" },
                    format!("<formula1>{a}</formula1><formula2>{b}</formula2>"),
                ),
            };
            rules += &format!(
                "<dataValidation type=\"{kind}\" allowBlank=\"1\" showErrorMessage=\"1\" sqref=\"{}\">{formula}</dataValidation>",
                span(*b)
            )
        }
        rules += "</dataValidations>";
        if let Some(pos) = ["<hyperlinks", "<extLst", "</worksheet>"]
            .iter()
            .filter_map(|v| text.find(v))
            .min()
        {
            text.insert_str(pos, &rules)
        }
    }
    text
}
pub fn write(m: &Book, bytes: Vec<u8>) -> Res<Vec<u8>> {
    let sheets = m.get_worksheets_properties().len() as u32;
    if !(0..sheets).any(|s| m.settings(s).is_some()) {
        return Ok(bytes);
    }
    let mut src = ZipArchive::new(Cursor::new(bytes)).map_err(err)?;
    let mut dest = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).map_err(err)?;
        let name = f.name().map_err(err)?.into_owned();
        if let Some(s) = name
            .strip_prefix("xl/worksheets/sheet")
            .and_then(|s| s.strip_suffix(".xml"))
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|n| n.checked_sub(1))
            && s < sheets
        {
            let mut t = String::new();
            f.read_to_string(&mut t).map_err(err)?;
            dest.start_file(name, SimpleFileOptions::default())
                .map_err(err)?;
            dest.write_all(patch(m, s, t).as_bytes()).map_err(err)?;
        } else {
            dest.raw_copy_file(f).map_err(err)?
        }
    }
    Ok(dest.finish().map_err(err)?.into_inner())
}
