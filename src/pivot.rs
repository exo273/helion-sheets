mod native;
use super::*;
pub(crate) use native::import;
use records::Block;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
const OPS: [&str; 9] = [
    "Suma",
    "Recuento",
    "Promedio",
    "Mínimo",
    "Máximo",
    "Recuento numérico",
    "Producto",
    "Desv. estándar",
    "Varianza",
];
const SHOW: [&str; 4] = [
    "Valores",
    "% del total general",
    "% de la fila",
    "% de la columna",
];
const ORDER: [&str; 3] = ["A → Z", "↓  Descendente", "↑  Ascendente"];
const MAX_CELLS: usize = 50000;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub source: u32,
    data: Block,
    row: i32,
    column: Option<i32>,
    measure: i32,
    op: usize,
    #[serde(default)]
    show: usize,
    #[serde(default)]
    sort: usize,
    filter: Option<(i32, String)>,
    visible: bool,
    totals: bool,
    #[serde(default)]
    pub offset: (i32, i32),
    #[serde(default)]
    extra_header: bool,
    #[serde(default)]
    caption: Option<String>,
    #[serde(default)]
    excluded: BTreeMap<i32, BTreeSet<String>>,
    pub height: i32,
    pub width: i32,
}
impl Spec {
    pub fn fields(&self, m: &Book) -> Option<ironcalc::base::SummaryFields> {
        let sheet = self.sheet(m).ok()?;
        let heading = |c| value(m, sheet, self.data.top, c);
        Some(ironcalc::base::SummaryFields {
            top: self.offset.0 + 1,
            left: self.offset.1 + 1,
            height: self.height,
            width: self.width,
            headers: 1 + i32::from(self.extra_header),
            totals: self.totals,
            measure: heading(self.measure),
            caption: self.caption.clone(),
            row: heading(self.row),
            column: self.column.map(heading),
        })
    }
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
            && self.show < SHOW.len()
            && self.sort < ORDER.len()
            && field(self.row)
            && field(self.measure)
            && self.column.is_none_or(|c| field(c) && c != self.row)
            && self.filter.as_ref().is_none_or(|(c, _)| field(*c))
            && check(&b.range(0)).is_ok()
            && self.height >= 0
            && self.width >= 0
            && self.excluded.keys().all(|&c| field(c))
            && (0..=ROWS - self.height).contains(&self.offset.0)
            && (0..=COLS - self.width).contains(&self.offset.1)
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
            let mut excluded = BTreeMap::new();
            for (mut c, set) in std::mem::take(&mut self.excluded) {
                if !shift(&mut c) {
                    return false;
                }
                excluded.insert(c, set);
            }
            self.excluded = excluded;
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
            show: 0,
            sort: 0,
            filter: None,
            visible: true,
            totals: true,
            offset: (0, 0),
            extra_header: false,
            caption: None,
            excluded: Default::default(),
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
    residual: f64,
    product: f64,
    mean: f64,
    m2: f64,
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
            self.product = if self.n == 0 { *x } else { self.product * x };
            let next = self.sum + x;
            self.residual += if self.sum.abs() >= x.abs() {
                (self.sum - next) + x
            } else {
                (x - next) + self.sum
            };
            self.sum = next;
            self.n += 1;
            let delta = x - self.mean;
            self.mean += delta / self.n as f64;
            self.m2 += delta * (x - self.mean);
        }
    }
    fn result(self, op: usize) -> Option<f64> {
        if op == 1 {
            return Some(self.count as f64);
        }
        if op == 5 {
            return Some(self.n as f64);
        }
        if self.n == 0 || (op >= 7 && self.n < 2) {
            return None;
        }
        Some(match op {
            0 => self.sum + self.residual,
            2 => (self.sum + self.residual) / self.n as f64,
            3 => self.min,
            4 => self.max,
            6 => self.product,
            7 => (self.m2 / (self.n - 1) as f64).sqrt(),
            _ => self.m2 / (self.n - 1) as f64,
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
        if p.excluded
            .iter()
            .any(|(&c, set)| native::key(m, s, r, c).is_some_and(|k| set.contains(&k)))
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
    if !matches!(p.op, 1 | 5) && grand.n == 0 {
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
    // Denominators always come from the original records, even without visible totals.
    let shown = |item: Option<Stats>, row: Stats, column: Stats| -> Res<Option<f64>> {
        let Some(n) = item.and_then(|v| v.result(p.op)) else {
            return Ok(None);
        };
        let base = match p.show {
            1 => grand,
            2 => row,
            3 => column,
            _ => return Ok(Some(n)),
        };
        let Some(d) = base.result(p.op) else {
            return Ok(None);
        };
        if d == 0. || !d.is_finite() {
            return Err("No se puede calcular el porcentaje con este total.".into());
        }
        Ok(Some(n / d))
    };
    let mut groups: Vec<_> = groups.into_iter().collect();
    if p.sort != 0 {
        groups.sort_by(
            |(a, _), (b, _)| match (totals[a].result(p.op), totals[b].result(p.op)) {
                (Some(x), Some(y)) if p.sort == 1 => y.total_cmp(&x),
                (Some(x), Some(y)) => x.total_cmp(&y),
                (x, y) => y.is_some().cmp(&x.is_some()),
            },
        );
    }
    let mut rows = vec![];
    for (key, items) in groups {
        let row = totals[&key];
        let mut numbers = cols
            .iter()
            .map(|(c, &column)| shown(items.get(c).copied(), row, column))
            .collect::<Res<Vec<_>>>()?;
        if side {
            numbers.push(shown(Some(row), row, grand)?)
        }
        rows.push((group(&key).to_string(), numbers));
    }
    if p.totals {
        let mut numbers = cols
            .values()
            .map(|&c| shown(Some(c), grand, c))
            .collect::<Res<Vec<_>>>()?;
        if side {
            numbers.push(shown(Some(grand), grand, grand)?)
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
    fn text(&self, extra: Option<(String, String)>) -> Res<String> {
        let mut w = csv::WriterBuilder::new().delimiter(9).from_writer(vec![]);
        let literal = |s: &String| format!("'{s}");
        if let Some((measure, column)) = extra {
            let mut line = vec![String::new(); self.headings.len()];
            line[0] = literal(&measure);
            line[1] = literal(&column);
            w.write_record(line).map_err(|e| e.to_string())?;
        }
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
    p.extra_header &= p.column.is_some();
    let extra = if p.extra_header {
        let s = p.sheet(m)?;
        Some((
            p.caption.clone().unwrap_or_else(|| {
                format!("{} · {}", OPS[p.op], value(m, s, p.data.top, p.measure))
            }),
            value(m, s, p.data.top, p.column.unwrap()),
        ))
    } else {
        None
    };
    let text = result.text(extra)?;
    let headers = 1 + i32::from(p.extra_header);
    let h = result.rows.len() as i32 + headers;
    let w = result.headings.len() as i32;
    let active = m.get_selected_sheet();
    let (dr, dc) = p.offset;
    let a = area(target.unwrap_or(active), dr + 1, dc + 1, h, w);
    check(&a)?;
    if let Some(s) = target {
        let old = m
            .settings(s)
            .and_then(|d| d.pivot.as_ref())
            .ok_or("No hay resumen en esta hoja")?;
        if s != active
            || old.offset != p.offset
            || (p.sheet(m)? == s
                && p.data.top <= dr + h.max(old.height)
                && p.data.bottom > dr
                && p.data.left <= dc + w.max(old.width)
                && p.data.right > dc)
        {
            return Err("Selecciona la hoja del resumen".into());
        }
        p.height = old.height;
        p.width = old.width;
        for r in 1..=h {
            for c in 1..=w {
                if (r > p.height || c > p.width)
                    && !m.get_cell_content(s, dr + r, dc + c)?.is_empty()
                {
                    return Err(format!(
                        "El resumen ocuparía {}. Mueve primero esa celda.",
                        addr(dr + r, dc + c)
                    ));
                }
            }
        }
        if m.get_merged_cells(s)?.iter().any(|g| {
            g.row <= dr + h.max(p.height)
                && g.column <= dc + w.max(p.width)
                && g.last_row() > dr
                && g.last_column() > dc
        }) {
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
        let a = area(s, dr + 1, dc + 1, h, w);
        if target.is_some() {
            m.range_clear_all(&area(s, dr + 1, dc + 1, p.height, p.width))?;
            ops += 1;
        }
        paste(m, s, dr + 1, dc + 1, &text, 9)?;
        ops += 1;
        styles::style_table(m, &a, 0, [true, true, true, p.totals])?;
        ops += 1;
        if p.show != 0 || !matches!(p.op, 1 | 5) {
            m.update_range_style(
                &area(s, dr + headers + 1, dc + 2, h - headers, w - 1),
                "num_fmt",
                if p.show != 0 { "0.00%" } else { "#,##0.00" },
            )?;
            ops += 1;
        }
        if target.is_none() {
            m.set_columns_width(s, 1, w, 176.)?;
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
    pub fn pivot_dialog(self: &Rc<Self>) {
        let active = self.sheet.get();
        let m = self.book.borrow();
        let current = m.settings(active).and_then(|d| d.pivot.clone());
        let target = current.as_ref().map(|_| active);
        let p = if let Some(p) = current {
            p
        } else {
            let Some(b) = self.table() else { return };
            if b.left >= b.right || b.right - b.left >= 256 || check(&b.range(active)).is_err() {
                self.error(
                    "Selecciona entre 2 y 256 columnas con encabezados y hasta 250.000 celdas.",
                );
                return;
            }
            Spec::new(&m, active, b)
        };
        let Ok(s) = p.sheet(&m) else {
            self.alert("No se encontró el origen");
            return;
        };
        let b = p.data;
        let source = &m.get_worksheets_properties()[s as usize].name;
        let names: Vec<_> = (b.left..=b.right)
            .map(|c| tools::heading(&m, s, b.top, c))
            .collect();
        let end = dim(&m, s).0.max(b.bottom);
        let (d, body) = tools::dialog(self, "Tabla dinámica");
        d.set_default_size(1020, 578);
        d.set_resizable(true);
        let title = label(&format!(
            "{}   ·   {source}   /   {}",
            tr("Origen"),
            styles::range(&b.range(s))
        ));
        title.set_xalign(0.);
        title.add_css_class("heading");
        body.append(&title);
        let panel = Row::new(Horizontal, 18);
        body.append(&panel);
        let side = Row::new(Vertical, 6);
        side.set_width_request(246);
        side.set_hexpand(false);
        panel.append(&side);
        let field = |title: &str, empty: Option<&str>, v: Option<i32>| {
            let l = label(tr(title));
            l.set_xalign(0.);
            l.add_css_class("heading");
            side.append(&l);
            let items: Vec<_> = empty
                .map(tr)
                .into_iter()
                .chain(names.iter().map(String::as_str))
                .collect();
            let dd = tools::dropdown(&items);
            dd.update_property(&[gtk::accessible::Property::Label(tr(title))]);
            dd.set_enable_search(items.len() > 10);
            dd.set_selected(v.map_or(0, |c| (c - b.left) as u32 + u32::from(empty.is_some())));
            side.append(&dd);
            dd
        };
        let row = field("Filas", None, Some(p.row));
        let column = field("Columnas", Some("Sin columnas"), p.column);
        let measure = field("Valores", None, Some(p.measure));
        let op = tools::dropdown(&OPS.map(tr));
        op.update_property(&[gtk::accessible::Property::Label(tr("Funciones"))]);
        op.set_selected(p.op as u32);
        side.append(&op);
        let filter = field("Filtro", Some("Sin filtro"), p.filter.as_ref().map(|v| v.0));
        let options = tools::dropdown(&[]);
        options.update_property(&[gtk::accessible::Property::Label(tr("Filtro"))]);
        options.set_enable_search(true);
        side.append(&options);
        let visible = gtk::CheckButton::with_label(tr("Solo filas visibles"));
        visible.set_active(p.visible);
        side.append(&visible);
        let totals = gtk::CheckButton::with_label(tr("Totales generales"));
        totals.set_active(p.totals);
        side.append(&totals);
        let extend = gtk::CheckButton::with_label(&format!("Ampliar hasta la fila {end}"));
        extend.set_visible(end > b.bottom);
        side.append(&extend);
        let keep = gtk::CheckButton::with_label(tr("Conservar filtros de Excel"));
        keep.set_active(true);
        keep.set_visible(!p.excluded.is_empty());
        side.append(&keep);
        let right = Row::new(Vertical, 10);
        right.set_hexpand(true);
        panel.append(&right);
        let status = label("");
        status.set_xalign(0.);
        status.add_css_class("heading");
        right.append(&status);
        let controls = Row::new(Horizontal, 8);
        let show = tools::dropdown(&SHOW.map(tr));
        show.set_selected(p.show as u32);
        let sort = tools::dropdown(&ORDER.map(tr));
        sort.set_selected(p.sort as u32);
        for (title, dd) in [("Valores", &show), ("Ordenar", &sort)] {
            dd.set_hexpand(true);
            dd.update_property(&[gtk::accessible::Property::Label(tr(title))]);
            controls.append(&label(tr(title)));
            controls.append(dd);
        }
        right.append(&controls);
        let scroll = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .min_content_width(315)
            .build();
        right.append(&scroll);
        let note = label(tr(if target.is_some() {
            "Al actualizar se reemplazan las celdas del resumen."
        } else {
            "Se creará una hoja nueva con el resumen."
        }));
        note.set_xalign(0.);
        note.add_css_class("dim-label");
        right.append(&note);
        drop(m);
        let choices = Rc::new(RefCell::new(Vec::<String>::new()));
        let busy = Rc::new(Cell::new(false));
        let draft = {
            let row = row.clone();
            let column = column.clone();
            let measure = measure.clone();
            let op = op.clone();
            let show = show.clone();
            let sort = sort.clone();
            let filter = filter.clone();
            let options = options.clone();
            let choices = choices.clone();
            let keep = keep.clone();
            let visible = visible.clone();
            let totals = totals.clone();
            let extend = extend.clone();
            let initial = p.clone();
            Rc::new(move || {
                let mut spec = initial.clone();
                spec.row = b.left + row.selected() as i32;
                spec.column = column.selected().checked_sub(1).map(|v| b.left + v as i32);
                spec.measure = b.left + measure.selected() as i32;
                if spec.measure != initial.measure || op.selected() as usize != initial.op {
                    spec.caption = None;
                }
                spec.op = op.selected() as usize;
                spec.show = show.selected() as usize;
                spec.sort = sort.selected() as usize;
                spec.filter = filter.selected().checked_sub(1).and_then(|i| {
                    choices
                        .borrow()
                        .get(options.selected() as usize)
                        .map(|v| (b.left + i as i32, v.clone()))
                });
                spec.totals = totals.is_active();
                if !keep.is_active() {
                    spec.excluded.clear()
                }
                spec.visible = visible.is_active();
                if extend.is_active() {
                    spec.data.bottom = end
                }
                spec
            })
        };
        let update = {
            let u = self.clone();
            let draft = draft.clone();
            let options = options.clone();
            let filter = filter.clone();
            let busy = busy.clone();
            let extend = extend.clone();
            Rc::new(move |rebuild: bool| {
                if busy.replace(true) {
                    return;
                }
                let m = u.book.borrow();
                if rebuild {
                    let c = filter.selected();
                    options.set_visible(c > 0);
                    if c > 0 {
                        let field = b.left + c as i32 - 1;
                        let old = draft().filter.or_else(|| p.filter.clone());
                        let items: Vec<_> =
                            (b.top + 1..=if extend.is_active() { end } else { b.bottom })
                                .map(|r| value(&m, s, r, field))
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect();
                        let idx = items
                            .iter()
                            .position(|t| old.as_ref().is_some_and(|(k, v)| *k == field && v == t))
                            .unwrap_or(0);
                        options.set_model(Some(&gtk::StringList::new(
                            &items.iter().map(|v| group(v)).collect::<Vec<_>>(),
                        )));
                        choices.replace(items);
                        options.set_selected(idx as u32);
                    }
                }
                let spec = draft();
                match summarize(&m, &spec) {
                    Ok(report) => {
                        status.set_text(&format!(
                            "{}   ·   {} {}   ·   {} {}",
                            tr("Vista previa"),
                            report.records,
                            tr("registros"),
                            report.rows.len() - usize::from(spec.totals),
                            tr("grupos")
                        ));
                        let body = Row::new(Vertical, 18);
                        body.append(&preview(&report, &spec));
                        if spec.show != 2 && (spec.totals || spec.column.is_none()) {
                            let title = format!(
                                "{} · {} / {}",
                                tr(OPS[spec.op]),
                                value(&m, s, b.top, spec.measure),
                                value(&m, s, b.top, spec.row)
                            );
                            body.append(&comparison(&report, &title, &spec));
                        }
                        scroll.set_child(Some(&body));
                    }
                    Err(e) => {
                        status.set_text(tr("Vista previa"));
                        let l = Label::new(Some(&e));
                        l.set_wrap(true);
                        scroll.set_child(Some(&l));
                    }
                }
                busy.set(false);
            })
        };
        for dd in [
            row,
            column,
            measure,
            op,
            show,
            sort,
            options,
            filter.clone(),
        ] {
            let rebuild = dd == filter;
            let weak = Rc::downgrade(&update);
            dd.connect_selected_notify(move |_| {
                if let Some(f) = weak.upgrade() {
                    f(rebuild)
                }
            });
        }
        for t in [totals, visible, keep, extend.clone()] {
            let rebuild = t == extend;
            let weak = Rc::downgrade(&update);
            t.connect_toggled(move |_| {
                if let Some(f) = weak.upgrade() {
                    f(rebuild)
                }
            });
        }
        d.connect_map(move |_| update(true));
        let u = self.clone();
        tools::apply(
            &d,
            &body,
            if target.is_some() {
                "Actualizar tabla"
            } else {
                "Crear tabla dinámica"
            },
            move || u.publish_pivot(draft(), target),
        );
    }
}
fn comparison(report: &Summary, title: &str, p: &Spec) -> Row {
    let body = Row::new(Vertical, 9);
    let mut items: Vec<_> = report
        .rows
        .iter()
        .take(report.rows.len() - usize::from(p.totals))
        .filter_map(|(key, v)| Some((key, v.last().copied().flatten()?)))
        .collect();
    items.sort_by(|a, b| b.1.total_cmp(&a.1));
    let max = items.iter().map(|(_, n)| n.abs()).fold(0., f64::max);
    let heading = label(&if items.len() > 6 {
        format!("{title}   ·   6 mayores")
    } else {
        title.into()
    });
    heading.add_css_class("heading");
    heading.set_xalign(0.);
    body.append(&heading);
    for (key, n) in items.into_iter().take(6) {
        let row = Row::new(Horizontal, 12);
        let l = label(key);
        l.set_width_chars(13);
        l.set_max_width_chars(13);
        l.set_xalign(0.);
        l.set_tooltip_text(Some(key));
        row.append(&l);
        let bar = gtk::ProgressBar::new();
        bar.set_valign(gtk::Align::Center);
        bar.set_hexpand(true);
        if max > 0. {
            bar.set_fraction(n.abs() / max)
        }
        if n < 0. {
            bar.add_css_class("negative");
            bar.set_inverted(true);
        }
        bar.add_css_class("summary");
        row.append(&bar);
        let amount = label(&display_value(n, p));
        amount.set_width_chars(12);
        amount.set_max_width_chars(12);
        amount.set_xalign(1.);
        row.append(&amount);
        body.append(&row);
    }
    body
}
fn display_value(x: f64, p: &Spec) -> String {
    if p.show != 0 {
        format!("{:.2}%", x * 100.).replace('.', ",")
    } else if matches!(p.op, 1 | 5) {
        number(x)
    } else {
        format!("{x:.2}").replace('.', ",")
    }
}
fn preview(report: &Summary, p: &Spec) -> gtk::Grid {
    let totals = p.totals;
    let grid = gtk::Grid::new();
    grid.set_valign(gtk::Align::Start);
    let cell = |r: i32, c: i32, t: &str, head: bool| {
        let l = label(t);
        l.set_tooltip_text(Some(t));
        l.set_xalign(if c == 0 { 0. } else { 1. });
        l.set_width_chars(if c == 0 { 12 } else { 8 });
        l.set_max_width_chars(19);
        l.set_hexpand(true);
        l.add_css_class(if head {
            "pivot-head"
        } else if r % 2 == 0 {
            "pivot-band"
        } else {
            "pivot-cell"
        });
        grid.attach(&l, c, r, 1, 1)
    };
    for (i, k) in report.headings.iter().take(16).enumerate() {
        cell(0, i as i32, k, true)
    }
    let n = report.rows.len();
    for (i, (k, values)) in report.rows.iter().enumerate().take(30) {
        let head = totals && i == n - 1;
        let r = i as i32 + 1;
        cell(r, 0, k, head);
        for (j, v) in values.iter().take(15).enumerate() {
            let t = v.map(|x| display_value(x, p)).unwrap_or_default();
            cell(r, j as i32 + 1, &t, head)
        }
    }
    if n > 30 || report.headings.len() > 16 {
        grid.attach(
            &label(tr("Vista parcial · La hoja incluirá el resumen completo")),
            0,
            31,
            3,
            1,
        )
    }
    grid
}
#[cfg(test)]
mod tests {
    use super::*;
    fn spec(m: &Book) -> Spec {
        let mut p = Spec::new(m, 0, Block::from(&area(0, 1, 1, 9, 7)));
        assert_eq!((p.row, p.measure), (2, 6));
        p.column = Some(3);
        p
    }
    #[test]
    fn numeric_aggregations() {
        let mut st = Stats::default();
        for v in [2., 4., 6.] {
            st.add(&CellValue::Number(v));
        }
        st.add(&CellValue::String("x".into()));
        for (op, n) in [12., 4., 4., 2., 6., 3., 48., 2., 4.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(st.result(op), Some(n));
        }
        let mut sums = Stats::default();
        for n in [1e16, 1., -1e16] {
            sums.add(&CellValue::Number(n));
        }
        assert_eq!(sums.result(0), Some(1.));
    }
    #[test]
    fn percentages_and_ranking() {
        let mut m = orders().unwrap();
        let mut p = spec(&m);
        p.sort = 1;
        p.totals = false;
        let sum = |row: &Vec<Option<f64>>| row.iter().flatten().sum::<f64>();
        let raw = summarize(&m, &p).unwrap();
        assert!(raw.rows.windows(2).all(|r| sum(&r[0].1) >= sum(&r[1].1)));
        p.show = 2;
        let r = summarize(&m, &p).unwrap();
        assert!(r.rows.iter().all(|(_, v)| (sum(v) - 1.).abs() < 1e-12));
        p.show = 3;
        let r = summarize(&m, &p).unwrap();
        for i in 0..r.headings.len() - 1 {
            assert!((r.rows.iter().filter_map(|(_, v)| v[i]).sum::<f64>() - 1.).abs() < 1e-12);
        }
        p.show = 1;
        p.totals = true;
        let s = publish(&mut m, p, None).unwrap();
        let copy = decode(&encode(&m).unwrap()).unwrap();
        let p = copy.settings(s).unwrap().pivot.as_ref().unwrap();
        assert_eq!((p.show, p.sort), (1, 1));
        assert!(value(&copy, s, p.height, p.width).contains("100"));
        assert!(matches!(
            copy.get_model()
                .get_cell_value_by_index(s, p.height, p.width),
            Ok(CellValue::Number(1.))
        ));
    }
    #[test]
    fn aggregate() {
        let m = orders().unwrap();
        let mut p = spec(&m);
        for (op, total) in [3260., 8., 407.5, 96., 900.].into_iter().enumerate() {
            p.op = op;
            let r = summarize(&m, &p).unwrap();
            assert_eq!(*r.rows.last().unwrap().1.last().unwrap(), Some(total));
        }
        p.op = 0;
        p.filter = Some((7, "Pendiente".into()));
        assert_eq!(summarize(&m, &p).unwrap().records, 2);
    }
    #[test]
    fn summary_reference_roundtrip() {
        let mut m = orders().unwrap();
        let p = spec(&m);
        let s = publish(&mut m, p, None).unwrap();
        for (i, suffix) in [
            "",
            r#", "Zona","Centro","Producto","Lámpara""#,
            r#","Zona","Ausente""#,
        ]
        .iter()
        .enumerate()
        {
            let f = crate::formulas::translate(
                &m,
                s,
                (i as i32 + 1, 9),
                &format!(r#"=GETPIVOTDATA("Importe",A1{suffix})"#),
            );
            m.set_user_input(s, i as i32 + 1, 9, &f).unwrap();
        }
        let copy = decode(&encode(&m).unwrap()).unwrap();
        for book in [&m, &copy] {
            assert_eq!(value(book, s, 1, 9), "3260");
            assert_eq!(value(book, s, 2, 9), "96");
            assert!(value(book, s, 3, 9).contains("REF"));
        }
    }
    #[test]
    fn refresh_and_undo() {
        let mut m = overview().unwrap();
        let p = spec(&m);
        let s = publish(&mut m, p, None).unwrap();
        assert_eq!(value(&m, s, 2, 1), "Centro");
        assert_eq!(value(&m, s, 1, 1), "Zona");
        assert_eq!(m.get_cell_content(s, 5, 6).unwrap(), "3260");
        m.travel(true).unwrap();
        assert_eq!(m.get_worksheets_properties().len(), 1);
        m.travel(false).unwrap();
        assert_eq!(value(&m, s, 2, 1), "Centro");
        assert!(m.settings(s).unwrap().pivot.is_some());
        let mut m = decode(&encode(&m).unwrap()).unwrap();
        let p = m.settings(s).unwrap().pivot.clone().unwrap();
        m.set_user_input(0, 2, 4, "4").unwrap();
        m.record(1);
        m.set_selected_sheet(s).unwrap();
        publish(&mut m, p.clone(), Some(s)).unwrap();
        assert_eq!(m.get_cell_content(s, 5, 6).unwrap(), "3292");
        m.travel(true).unwrap();
        assert_eq!(m.get_cell_content(s, 5, 6).unwrap(), "3260");
        m.set_user_input(0, 2, 2, "Oeste").unwrap();
        m.set_user_input(s, 6, 2, "nota").unwrap();
        assert!(publish(&mut m, p, Some(s)).is_err());
        assert_eq!(value(&m, s, 6, 2), "nota");
    }

    #[test]
    fn source_filter_and_structure() {
        let mut m = orders().unwrap();
        let mut p = spec(&m);
        m.settings_mut(0)
            .filter
            .as_mut()
            .unwrap()
            .keep
            .insert(7, BTreeSet::from(["Pendiente".to_string()]));
        let report = summarize(&m, &p).unwrap();
        assert_eq!(report.records, 2);
        assert_eq!(report.rows.last().unwrap().1.last(), Some(&Some(1350.)));
        p.visible = false;
        assert_eq!(summarize(&m, &p).unwrap().records, 8);
        let s = publish(&mut m, p, None).unwrap();
        m.set_selected_sheet(0).unwrap();
        m.restructure(&area(0, 2, 2, 1, 1), false, true).unwrap();
        m.record(1);
        let updated = m.settings(s).unwrap().pivot.clone().unwrap();
        assert_eq!((updated.row, updated.measure), (3, 7));
        assert_eq!(summarize(&m, &updated).unwrap().records, 8);
        m.travel(true).unwrap();
        assert_eq!(m.settings(s).unwrap().pivot.as_ref().unwrap().row, 2);
    }
    #[test]
    fn literals_and_blanks() {
        let mut m = empty();
        paste(&mut m, 0, 1, 1, "Grupo\tPrecio\n'=1+1\t1,5\nA\t\nA\t-2", 9).unwrap();
        let mut p = Spec::new(&m, 0, Block::from(&area(0, 1, 1, 4, 2)));
        p.row = 1;
        p.measure = 2;
        p.op = 2;
        let s = publish(&mut m, p, None).unwrap();
        assert_eq!(value(&m, s, 2, 1), "=1+1");
        assert!(
            matches!(m.get_model().get_cell_value_by_index(s,4,2),Ok(CellValue::Number(n)) if n == -0.25)
        );
    }
}
