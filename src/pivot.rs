use super::*;
use records::Block;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
const OPS: [&str; 5] = ["Suma", "Recuento", "Promedio", "Mínimo", "Máximo"];
const MAX_CELLS: usize = 50000;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub source: u32,
    data: Block,
    row: i32,
    column: Option<i32>,
    measure: i32,
    op: usize,
    filter: Option<(i32, String)>,
    visible: bool,
    totals: bool,
    pub height: i32,
    pub width: i32,
}
impl Spec {
    fn sheet(&self, m: &Book) -> Res<u32> {
        m.get_model()
            .workbook
            .worksheets
            .iter()
            .position(|v| v.sheet_id == self.source)
            .map(|v| v as u32)
            .ok_or_else(|| "No se encontró la hoja de origen".into())
    }
    fn valid(&self) -> bool {
        let b = self.data;
        let field = |c: i32| (b.left..=b.right).contains(&c);
        b.top > 0
            && b.bottom <= ROWS
            && b.bottom > b.top
            && b.left > 0
            && b.right <= COLS
            && b.right > b.left
            && b.right - b.left < 256
            && self.op < OPS.len()
            && field(self.row)
            && field(self.measure)
            && self.column.is_none_or(|c| field(c) && c != self.row)
            && self.filter.as_ref().is_none_or(|(c, _)| field(*c))
            && check(&b.range(0)).is_ok()
            && self.height >= 0
            && self.width >= 0
            && self.height <= ROWS
            && self.width <= COLS
            && self.height as usize * self.width as usize <= MAX_CELLS
    }
    pub fn adjust(&mut self, rows: bool, insert: bool, at: i32, n: i32) -> bool {
        let shift = |v: &mut i32| {
            if *v >= at {
                if !insert && *v < at + n {
                    return false;
                }
                *v += if insert { n } else { -n };
            }
            true
        };
        if !rows {
            for c in [
                Some(&mut self.row),
                self.column.as_mut(),
                Some(&mut self.measure),
                self.filter.as_mut().map(|p| &mut p.0),
            ]
            .into_iter()
            .flatten()
            {
                if !shift(c) {
                    return false;
                }
            }
        }
        let (lo, hi) = if rows {
            (&mut self.data.top, &mut self.data.bottom)
        } else {
            (&mut self.data.left, &mut self.data.right)
        };
        if !shift(lo) {
            return false;
        }
        if !shift(hi) {
            *hi = at - 1
        }
        self.valid()
    }
    fn new(m: &Book, s: u32, data: Block) -> Self {
        let numeric = |c| {
            (data.top + 1..=data.bottom.min(data.top + 40)).any(|r| {
                matches!(
                    m.get_model().get_cell_value_by_index(s, r, c),
                    Ok(CellValue::Number(_))
                )
            })
        };
        let measure = (data.left..=data.right)
            .rev()
            .find(|&c| numeric(c))
            .unwrap_or(data.right);
        let row = (data.left..=data.right)
            .filter(|&c| c != measure && !numeric(c))
            .find(|&c| {
                let mut seen = BTreeSet::new();
                (data.top + 1..=data.bottom.min(data.top + 40))
                    .any(|r| !seen.insert(value(m, s, r, c)))
            })
            .unwrap_or(data.left);
        Self {
            source: m.id(s),
            data,
            row,
            column: None,
            measure,
            op: if numeric(measure) { 0 } else { 1 },
            filter: None,
            visible: true,
            totals: true,
            height: 0,
            width: 0,
        }
    }
}
const NS: &str = "urn:helion:pivot:1";
// Save the sheet name on disk because XLSX writers may renumber sheet IDs.
pub fn write(m: &Book, p: &Spec, text: &mut String) {
    let Ok(s) = p.sheet(m) else { return };
    let name = &m.get_model().workbook.worksheets[s as usize].name;
    let Ok(json) = serde_json::to_string(&(name, p)) else {
        return;
    };
    let ext = format!(
        r#"<ext uri="{NS}"><hp:summary xmlns:hp="{NS}">{}</hp:summary></ext>"#,
        validation::xml(&json)
    );
    if let Some(i) = text.rfind("</extLst>") {
        text.insert_str(i, &ext)
    } else if let Some(i) = text.rfind("</worksheet>") {
        text.insert_str(i, &format!("<extLst>{ext}</extLst>"))
    }
}
pub fn read(m: &mut Book, s: u32, text: &str) {
    if let Ok(doc) = roxmltree::Document::parse(text)
        && let Some(t) = doc
            .descendants()
            .find(|n| n.has_tag_name((NS, "summary")))
            .and_then(|n| n.text())
        && let Ok((name, mut p)) = serde_json::from_str::<(String, Spec)>(t)
        && let Some(src) = m
            .get_model()
            .workbook
            .worksheets
            .iter()
            .position(|v| v.name == name)
        && src != s as usize
        && p.valid()
        && p.width >= 2
        && p.height >= 2
    {
        p.source = m.id(src as u32);
        m.settings_mut(s).pivot = Some(p)
    }
}

#[derive(Default, Clone, Copy)]
struct Stats {
    sum: f64,
    count: usize,
    n: usize,
    min: f64,
    max: f64,
}
impl Stats {
    fn add(&mut self, v: &CellValue) {
        if !matches!(v, CellValue::None) {
            self.count += 1
        }
        if let CellValue::Number(x) = v {
            if self.n == 0 {
                self.min = *x;
                self.max = *x;
            }
            self.min = self.min.min(*x);
            self.max = self.max.max(*x);
            self.sum += *x;
            self.n += 1;
        }
    }
    fn result(self, op: usize) -> Option<f64> {
        if op == 1 {
            return Some(self.count as f64);
        }
        if self.n == 0 {
            return None;
        }
        Some(match op {
            0 => self.sum,
            2 => self.sum / self.n as f64,
            3 => self.min,
            _ => self.max,
        })
    }
}
fn group(t: &str) -> &str {
    if t.is_empty() { "(En blanco)" } else { t }
}
struct Summary {
    headings: Vec<String>,
    rows: Vec<(String, Vec<Option<f64>>)>,
    records: usize,
}
