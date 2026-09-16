use super::*;
use crate::{
    grid::color,
    styles::{choice, group, rgb, tile},
    tools::{apply, dialog, dropdown, heading},
};
use gtk::cairo::{Context as C, LinearGradient};
use std::f64::consts::{FRAC_PI_2, TAU};
pub const COLORS: [[&str; 6]; 4] = [
    [
        "#008968", "#5084de", "#f6a544", "#9665cd", "#eb6759", "#39b7ac",
    ],
    [
        "#f47861", "#f7a448", "#ebbd72", "#50496e", "#549a9c", "#bb6689",
    ],
    [
        "#397ad9", "#43cfc2", "#7564cc", "#97bee9", "#118994", "#374872",
    ],
    [
        "#8758c9", "#dc6b9f", "#61569d", "#f9a56d", "#e87061", "#5d9ee2",
    ],
];
const TYPES: [&str; 5] = ["Columnas", "Barras", "Línea", "Circular", "Anillo"];
const FINISH: [&str; 7] = [
    "Plano",
    "Mate",
    "Cristal",
    "Esmerilado",
    "Metal",
    "Perla",
    "Brillo",
];
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chart {
    pub title: String,
    pub kind: usize,
    pub palette: usize,
    pub finish: usize,
    pub depth: bool,
    pub labels: bool,
    pub start: i32,
    pub end: i32,
    pub category: i32,
    pub values: i32,
    pub anchor: Pos,
}
pub const W: f64 = 540.;
pub const H: f64 = 278.;
pub type Point = (String, Option<f64>);
impl Chart {
    pub fn valid(&self) -> bool {
        self.kind < TYPES.len()
            && self.palette < COLORS.len()
            && self.finish < FINISH.len()
            && (1..=ROWS).contains(&self.start)
            && (self.start..=ROWS).contains(&self.end)
            && self.end - self.start < 1000
            && [self.category, self.values, self.anchor.1]
                .iter()
                .all(|n| (1..=COLS).contains(n))
            && (1..=ROWS).contains(&self.anchor.0)
    }
    pub fn points(&self, m: &Book, s: u32, visible: bool) -> Vec<Point> {
        (self.start..=self.end)
            .filter(|r| !visible || !m.hidden.contains(r))
            .map(|r| {
                let v = match m.get_model().get_cell_value_by_index(s, r, self.values) {
                    Ok(CellValue::Number(n)) if n.is_finite() => Some(n),
                    _ => None,
                };
                (value(m, s, r, self.category), v)
            })
            .collect()
    }
    pub fn check(&self, p: &[Point]) -> Res<()> {
        if !self.valid() {
            return Err("Selecciona entre 1 y 1000 filas".into());
        }
        if !p.iter().any(|v| v.1.is_some()) {
            return Err("Elige una columna con valores numéricos".into());
        }
        if self.kind >= 3
            && (!p.iter().any(|v| v.1.is_some_and(|n| n > 0.))
                || p.iter().any(|v| v.1.is_some_and(|n| n < 0.)))
        {
            return Err("Para sectores usa valores positivos o cero".into());
        }
        Ok(())
    }
    pub fn adjust(&mut self, rows: bool, insert: bool, at: i32, n: i32) -> bool {
        let shift = |v: &mut i32| {
            if *v >= at {
                if insert {
                    *v += n
                } else if *v >= at + n {
                    *v -= n
                } else {
                    return false;
                }
            }
            true
        };
        if rows {
            if !shift(&mut self.anchor.0) {
                self.anchor.0 = at
            }
            if !insert && at <= self.start && at + n > self.end {
                return false;
            }
            if !shift(&mut self.start) {
                self.start = at
            }
            if !shift(&mut self.end) {
                self.end = at - 1
            }
        } else {
            if !shift(&mut self.anchor.1) {
                self.anchor.1 = at
            }
            if !shift(&mut self.category) || !shift(&mut self.values) {
                return false;
            }
        }
        self.valid()
    }
}
fn rounded(c: &C, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.).min(h / 2.);
    c.new_sub_path();
    for (i, (a, b)) in [
        (x + w - r, y + r),
        (x + w - r, y + h - r),
        (x + r, y + h - r),
        (x + r, y + r),
    ]
    .iter()
    .enumerate()
    {
        let t = i as f64 * FRAC_PI_2;
        c.arc(*a, *b, r, t - FRAC_PI_2, t)
    }
    c.close_path()
}
