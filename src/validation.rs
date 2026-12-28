// IronCalc handles the workbook. Supplement worksheet XML with range rules and value filters.
use super::*;
use crate::records::{Block, Filter, Rule};
use roxmltree::Document;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn xml(s: &str) -> String {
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
    if !d.charts.is_empty() {
        let pos = text
            .rfind("<extLst")
            .or_else(|| text.rfind("</worksheet>"))
            .unwrap_or(text.len());
        text.insert_str(pos, r#"<drawing r:id="rHelionDrawing"/>"#);
    }
    if let Some(p) = &d.pivot {
        crate::pivot::write(m, p, &mut text);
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
    let mut extra = drawing::Parts::build(m);
    for i in 0..src.len() {
        let mut f = src.by_index(i).map_err(err)?;
        let name = f.name().map_err(err)?.into_owned();
        if name == "[Content_Types].xml" && !extra.types.is_empty() {
            let mut t = String::new();
            f.read_to_string(&mut t).map_err(err)?;
            dest.start_file(name, SimpleFileOptions::default())
                .map_err(err)?;
            dest.write_all(
                t.replace("</Types>", &format!("{}</Types>", extra.types))
                    .as_bytes(),
            )
            .map_err(err)?;
        } else if let Some(link) = extra.files.remove(&name) {
            let mut t = String::new();
            f.read_to_string(&mut t).map_err(err)?;
            dest.start_file(name, SimpleFileOptions::default())
                .map_err(err)?;
            let rel = link.split_once('>').ok_or("Relación no válida")?.1;
            dest.write_all(t.replace("</Relationships>", rel).as_bytes())
                .map_err(err)?;
        } else if let Some(s) = name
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
    for (name, xml) in extra.files {
        dest.start_file(name, SimpleFileOptions::default())
            .map_err(err)?;
        dest.write_all(xml.as_bytes()).map_err(err)?;
    }
    Ok(dest.finish().map_err(err)?.into_inner())
}
fn parse_sheet(m: &mut Book, s: u32, t: &str) -> Res<()> {
    let doc = Document::parse(t).map_err(err)?;
    for n in doc
        .descendants()
        .filter(|n| n.has_tag_name("dataValidation"))
    {
        let formula = |name: &str| {
            n.children()
                .find(|v| v.has_tag_name(name))
                .and_then(|v| v.text())
                .unwrap_or("")
        };
        let f = formula("formula1");
        let rule = match n.attribute("type") {
            Some("list") if f.len() > 2 && f.starts_with('"') && f.ends_with('"') => {
                Rule::List(f[1..f.len() - 1].split(',').map(str::to_string).collect())
            }
            Some(kind @ ("whole" | "decimal"))
                if n.attribute("operator").unwrap_or("between") == "between" =>
            {
                let (Ok(a), Ok(b)) = (f.parse(), formula("formula2").parse()) else {
                    continue;
                };
                Rule::Between(kind == "whole", a, b)
            }
            _ => continue,
        };
        for b in n
            .attribute("sqref")
            .unwrap_or("")
            .split_whitespace()
            .filter_map(block)
        {
            m.settings_mut(s).rules.push((b, rule.clone()))
        }
    }
    if let Some(n) = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("autoFilter"))
        && let Some(b) = n.attribute("ref").and_then(block)
        && check(&b.range(s)).is_ok()
    {
        let mut f = Filter {
            block: b,
            keep: Default::default(),
        };
        for node in n.children().filter(|n| n.has_tag_name("filterColumn")) {
            if let Some(i) = node
                .attribute("colId")
                .and_then(|x| x.parse::<i32>().ok())
                .filter(|i| *i >= 0 && *i <= b.right - b.left)
                && let Some(list) = node.children().find(|n| n.has_tag_name("filters"))
            {
                let mut set = std::collections::BTreeSet::new();
                if matches!(list.attribute("blank"), Some("1" | "true")) {
                    set.insert(String::new());
                }
                for item in list.children().filter_map(|n| n.attribute("val")) {
                    set.insert(item.to_owned());
                }
                if !set.is_empty() {
                    let c = b.left + i;
                    let mut displayed = std::collections::BTreeSet::new();
                    for r in b.top + 1..=b.bottom {
                        let label = value(m, s, r, c);
                        if set.contains(&label)
                            || matches!(m.get_model().get_cell_value_by_index(s,r,c),Ok(CellValue::Number(v)) if set.contains(&v.to_string()))
                        {
                            displayed.insert(label);
                        }
                    }
                    f.keep
                        .insert(c, if displayed.is_empty() { set } else { displayed });
                }
            }
        }
        if !f.keep.is_empty() {
            for r in b.top + 1..=b.bottom {
                if m.get_model().is_row_hidden(s, r)?
                    && f.keep
                        .iter()
                        .any(|(&c, set)| !set.contains(&value(m, s, r, c)))
                {
                    m.set_rows_hidden(s, r, r, false)?;
                }
            }
        }
        m.settings_mut(s).filter = Some(f)
    }
    Ok(())
}
pub fn read(m: &mut Book, bytes: &[u8], stage: &crate::book::Progress<'_>) -> Res<()> {
    let mut src = ZipArchive::new(Cursor::new(bytes)).map_err(err)?;
    stage("Comprobando compatibilidad…")?;
    m.compatibility = crate::files::compatibility(src.file_names().flatten());
    m.macros = crate::macros::embedded(&mut src);
    let mut read = |name: &str| -> Res<String> {
        let mut t = String::new();
        src.by_name(name)
            .map_err(err)?
            .read_to_string(&mut t)
            .map_err(err)?;
        Ok(t)
    };
    let workbook = read("xl/workbook.xml")?;
    let rels = read("xl/_rels/workbook.xml.rels")?;
    let rels = Document::parse(&rels).map_err(err)?;
    let wb = Document::parse(&workbook).map_err(err)?;
    for (i, sheet) in wb
        .descendants()
        .filter(|n| n.has_tag_name("sheet"))
        .enumerate()
        .take(m.get_worksheets_properties().len())
    {
        stage("Cargando filtros y gráficos…")?;
        let Some(id) = sheet.attributes().find(|a| a.name() == "id") else {
            continue;
        };
        let Some(path) = rels
            .descendants()
            .find(|n| n.attribute("Id") == Some(id.value()))
            .and_then(|r| r.attribute("Target"))
        else {
            continue;
        };
        let path = if path.starts_with('/') {
            path.trim_start_matches('/').to_owned()
        } else {
            format!("xl/{path}")
        };
        let t = read(&path)?;
        if t.contains("urn:helion:pivot:1") {
            crate::pivot::read(m, i as u32, &t);
        }
        if t.contains("drawing") {
            drawing::read(m, i as u32, &path, &t, &mut read)
        }
        if t.contains("dataValidation") || t.contains("autoFilter") {
            parse_sheet(m, i as u32, &t)?
        }
    }
    m.loaded();
    let first = m
        .get_worksheets_properties()
        .iter()
        .position(|s| s.state.eq_ignore_ascii_case("visible"))
        .unwrap_or(0) as u32;
    let _ = m.set_selected_sheet(first);
    m.refilter();

    Ok(())
}
