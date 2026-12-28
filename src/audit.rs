use super::*;
use std::io::{Cursor, Read};
#[test]
#[ignore = "Set SHEETS_AUDIT to a directory of XLSX/XLSM fixtures"]
fn compare_books() {
    let path = std::env::var("SHEETS_AUDIT").unwrap();
    let mut compared = 0;
    let mut failures = 0;
    let mut discrepancies = 0;
    for entry in fs::read_dir(path).unwrap().flatten() {
        let path = entry.path();
        if !matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("xlsx" | "xlsm")
        ) {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy();
        let data = fs::read(&path).unwrap();
        let mut m = match decode(&data) {
            Ok(m) => m,
            Err(e) => {
                failures += 1;
                println!("FAIL {name} {e}");
                continue;
            }
        };
        if std::env::var_os("SHEETS_AUDIT_US").is_some() {
            m.set_us_text_numbers(true);
            m.refilter();
        }
        let m = if std::env::var_os("SHEETS_ROUNDTRIP").is_some() {
            decode(&encode(&m).unwrap()).unwrap()
        } else {
            m
        };
        let mut z = zip::ZipArchive::new(Cursor::new(&data)).unwrap();
        let mut xml = String::new();
        z.by_name("xl/workbook.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let mut rel = String::new();
        z.by_name("xl/_rels/workbook.xml.rels")
            .unwrap()
            .read_to_string(&mut rel)
            .unwrap();
        let relationships = roxmltree::Document::parse(&rel).unwrap();
        let book = roxmltree::Document::parse(&xml).unwrap();
        let (mut total, mut bad, mut links) = (0, 0, 0);
        for sheet in book.descendants().filter(|n| n.has_tag_name("sheet")) {
            let id = sheet
                .attributes()
                .find(|a| a.name() == "id")
                .unwrap()
                .value();
            let target = relationships
                .descendants()
                .find(|n| n.attribute("Id") == Some(id))
                .unwrap()
                .attribute("Target")
                .unwrap();
            let target = format!("xl/{}", target.trim_start_matches("/xl/"));
            if !target.starts_with("xl/worksheets/") {
                continue;
            }
            let s = m
                .get_worksheets_properties()
                .iter()
                .position(|p| Some(p.name.as_str()) == sheet.attribute("name"))
                .unwrap();
            links += m.get_links_list(s as u32).unwrap().len();
            let mut t = String::new();
            let mut f = z.by_name(&target).unwrap();
            f.read_to_string(&mut t).unwrap();
            let doc = roxmltree::Document::parse(&t).unwrap();
            for c in doc.descendants().filter(|n| n.has_tag_name("c")) {
                let Some(_) = c.children().find(|n| n.has_tag_name("f")) else {
                    continue;
                };
                let Some(expected) = c.children().find(|n| n.has_tag_name("v")).and_then(|v| {
                    v.text()
                        .or_else(|| (c.attribute("t") == Some("str")).then_some(""))
                }) else {
                    continue;
                };
                let Some((r, col)) = c.attribute("r").and_then(parse) else {
                    continue;
                };
                let actual = match m
                    .get_model()
                    .get_cell_value_by_index(s as u32, r, col)
                    .unwrap()
                {
                    CellValue::Number(v) => v.to_string(),
                    CellValue::String(v) => v,
                    CellValue::Boolean(v) => i32::from(v).to_string(),
                    CellValue::None => String::new(),
                };
                total += 1;
                let same = match c.attribute("t").unwrap_or("n") {
                    "n" => match (expected.parse::<f64>(), actual.parse::<f64>()) {
                        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-8 * a.abs().max(1.),
                        _ => false,
                    },
                    "e" => {
                        (match expected {
                            "#VALUE!" => "#¡VALOR!",
                            "#NAME?" => "#¿NOMBRE?",
                            "#REF!" => "#¡REF!",
                            "#DIV/0!" => "#¡DIV/0!",
                            "#NUM!" => "#¡NUM!",
                            "#NULL!" => "#NULL!",
                            e => e,
                        }) == actual
                    }
                    _ => expected == actual,
                };
                if !same {
                    bad += 1;
                    println!("DIFF {name} sheet {} {}", s + 1, c.attribute("r").unwrap());
                }
            }
        }
        compared += total;
        discrepancies += bad;
        println!(
            "BOOK {name} {total} {bad} {links} {}",
            m.macros
                .as_ref()
                .and_then(|p| p.as_ref().ok())
                .map_or(0, |p| p.len())
        );
    }
    assert!(compared > 0);
    assert_eq!(failures, 0);
    if std::env::var_os("SHEETS_AUDIT_STRICT").is_some() {
        assert_eq!(
            discrepancies, 0,
            "Formula results differ from workbook caches"
        );
    }
}
