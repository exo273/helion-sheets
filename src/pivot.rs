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
fn summarize(m: &Book, p: &Spec) -> Res<Summary> {
    if !p.valid() {
        return Err("Revisa el rango y elige campos distintos para filas y columnas.".into());
    }
    let s = p.sheet(m)?;
    let b = p.data;
    let filter = m
        .settings(s)
        .and_then(|d| d.filter.as_ref())
        .filter(|_| p.visible);
    let mut groups: BTreeMap<String, BTreeMap<String, Stats>> = BTreeMap::new();
    let mut cols: BTreeMap<String, Stats> = BTreeMap::new();
    let mut totals: BTreeMap<String, Stats> = BTreeMap::new();
    let mut grand = Stats::default();
    let mut records = 0;
    for r in b.top + 1..=b.bottom {
        if filter.is_some_and(|f| {
            r > f.block.top
                && r <= f.block.bottom
                && f.keep
                    .iter()
                    .any(|(&c, set)| !set.contains(&value(m, s, r, c)))
        }) {
            continue;
        }
        if let Some((c, expected)) = &p.filter
            && value(m, s, r, *c) != *expected
        {
            continue;
        }
        let row = value(m, s, r, p.row);
        let key = p.column.map(|c| value(m, s, r, c)).unwrap_or_default();
        let v = m.get_model().get_cell_value_by_index(s, r, p.measure)?;
        if row.is_empty() && key.is_empty() && matches!(v, CellValue::None) {
            continue;
        }
        records += 1;
        grand.add(&v);
        totals.entry(row.clone()).or_default().add(&v);
        cols.entry(key.clone()).or_default().add(&v);
        groups
            .entry(row)
            .or_default()
            .entry(key)
            .or_default()
            .add(&v);
        if cols.len() > 254
            || (cols.len() + 1 + usize::from(p.totals && p.column.is_some()))
                * (groups.len() + 1 + usize::from(p.totals))
                > MAX_CELLS
        {
            return Err("Demasiados grupos. Filtra los registros o elige otro campo.".into());
        }
    }
    if records == 0 {
        return Err("No hay registros para estos filtros.".into());
    }
    if p.op != 1 && grand.n == 0 {
        return Err("Elige un campo numérico o usa Recuento.".into());
    }
    let heading = |c| {
        let v = value(m, s, b.top, c);
        if v.is_empty() { col(c) } else { v }
    };
    let mut headings = vec![heading(p.row)];
    if p.column.is_some() {
        headings.extend(cols.keys().map(|v| group(v).to_string()))
    } else {
        headings.push(format!("{} · {}", OPS[p.op], heading(p.measure)))
    }
    let side = p.totals && p.column.is_some();
    if side {
        headings.push("Total general".into())
    }
    let mut rows = vec![];
    for (key, items) in groups {
        let mut numbers: Vec<_> = cols
            .keys()
            .map(|c| items.get(c).and_then(|v| v.result(p.op)))
            .collect();
        if side {
            numbers.push(totals[&key].result(p.op))
        }
        rows.push((group(&key).to_string(), numbers));
    }
    if p.totals {
        let mut numbers: Vec<_> = cols.values().map(|v| v.result(p.op)).collect();
        if side {
            numbers.push(grand.result(p.op))
        }
        rows.push(("Total general".to_string(), numbers))
    }
    if rows
        .iter()
        .any(|(_, v)| v.iter().flatten().any(|n| !n.is_finite()))
    {
        return Err("Resultado fuera de rango".into());
    }
    Ok(Summary {
        headings,
        rows,
        records,
    })
}

fn number(n: f64) -> String {
    n.to_string().replace('.', ",")
}
impl Summary {
    fn text(&self) -> Res<String> {
        let mut w = csv::WriterBuilder::new().delimiter(9).from_writer(vec![]);
        let literal = |s: &String| format!("'{s}");
        w.write_record(self.headings.iter().map(literal))
            .map_err(|e| e.to_string())?;
        for (k, v) in &self.rows {
            w.write_record(
                std::iter::once(literal(k))
                    .chain(v.iter().map(|n| n.map(number).unwrap_or_default())),
            )
            .map_err(|e| e.to_string())?;
        }
        String::from_utf8(w.into_inner().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}
fn publish(m: &mut Book, mut p: Spec, target: Option<u32>) -> Res<u32> {
    let result = summarize(m, &p)?;
    let text = result.text()?;
    let h = result.rows.len() as i32 + 1;
    let w = result.headings.len() as i32;
    let active = m.get_selected_sheet();
    if let Some(s) = target {
        let old = m
            .settings(s)
            .and_then(|d| d.pivot.as_ref())
            .ok_or("No hay resumen en esta hoja")?;
        if s != active || p.sheet(m)? == s {
            return Err("Selecciona la hoja del resumen".into());
        }
        p.height = old.height;
        p.width = old.width;
        for r in 1..=h {
            for c in 1..=w {
                if (r > p.height || c > p.width) && !m.get_cell_content(s, r, c)?.is_empty() {
                    return Err(format!(
                        "El resumen ocuparía {}. Mueve primero esa celda.",
                        addr(r, c)
                    ));
                }
            }
        }
        if m.get_merged_cells(s)?
            .iter()
            .any(|g| g.row <= h.max(p.height) && g.column <= w.max(p.width))
        {
            return Err("Separa las celdas combinadas del resumen antes de actualizarlo.".into());
        }
    }
    let mut ops = 0;
    let applied = (|| -> Res<u32> {
        if target.is_none() {
            let names = m.get_worksheets_properties();
            let title = (1..)
                .map(|i| format!("Resumen {i}"))
                .find(|t| !names.iter().any(|v| v.name.eq_ignore_ascii_case(t)))
                .unwrap();
            m.new_sheet()?;
            ops += 1;
            let s = m.get_selected_sheet();
            m.rename_sheet(s, &title)?;
            ops += 1;
        }
        let s = m.get_selected_sheet();
        let a = area(s, 1, 1, h, w);
        if target.is_some() {
            m.range_clear_all(&area(s, 1, 1, p.height, p.width))?;
            ops += 1;
        }
        paste(m, s, 1, 1, &text, 9)?;
        ops += 1;
        styles::style_table(m, &a, 0, [true, true, true, p.totals])?;
        ops += 1;
        if p.op != 1 {
            m.update_range_style(&area(s, 2, 2, h - 1, w - 1), "num_fmt", "#,##0.00")?;
            ops += 1;
        }
        if target.is_none() || w > p.width {
            m.set_columns_width(s, if target.is_none() { 1 } else { p.width + 1 }, w, 176.)?;
            ops += 1;
        }
        if target.is_none() {
            m.set_frozen_rows_count(s, 1)?;
            ops += 1;
        }
        p.width = w;
        p.height = h;
        m.settings_mut(s).pivot = Some(p);
        Ok(s)
    })();
    match applied {
        Ok(s) => {
            m.record(ops);
            Ok(s)
        }
        Err(e) => {
            for _ in 0..ops {
                m.undo()?
            }
            m.set_selected_sheet(active)?;
            Err(e)
        }
    }
}

impl Ui {
    fn publish_pivot(self: &Rc<Self>, p: Spec, target: Option<u32>) -> Res<()> {
        let s = publish(&mut self.book.borrow_mut(), p, target)?;
        self.modified();
        self.switch(s);
        self.error("Tabla dinámica   ·   Datos → Actualizar resumen");
        Ok(())
    }
    pub fn refresh_pivot(self: &Rc<Self>) {
        let s = self.sheet.get();
        let Some(p) = self.book.borrow().settings(s).and_then(|d| d.pivot.clone()) else {
            self.error("Selecciona una hoja de tabla dinámica");
            return;
        };
        if let Err(e) = self.publish_pivot(p, Some(s)) {
            self.alert(&e)
        }
    }
}
