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
// Diagonal light profiles from Helion Slides, rendered on the same Cairo path as the silhouette.
fn coat(c: &C, tone: &str, finish: usize, depth: bool) {
    let (r, g, b) = rgb(tone);
    let Ok((x, y, a, z)) = c.path_extents() else {
        return;
    };
    let grad = LinearGradient::new(x, y, a.max(x + 0.1), z.max(y + 0.1));
    let stops: &[(f64, f64)] = match finish {
        1 => &[(0., 0.35), (0.7, 0.), (1., -0.13)],
        2 => &[
            (0., 0.83),
            (0.26, 0.16),
            (0.45, 0.34),
            (0.47, 0.02),
            (0.77, -0.14),
            (1., 0.53),
        ],
        3 => &[(0., 0.44), (0.52, 0.04), (1., 0.26)],
        4 => &[
            (0., -0.42),
            (0.21, 0.32),
            (0.39, 0.85),
            (0.51, -0.22),
            (0.77, 0.24),
            (1., -0.36),
        ],
        5 => &[(0., 0.25), (0.38, 0.89), (0.72, 0.41), (1., -0.1)],
        6 => &[(0., 0.61), (0.45, 0.14), (0.46, -0.08), (1., 0.17)],
        _ => &[(0., 0.), (1., 0.)],
    };
    for &(t, v) in stops {
        let f = |n: f64| n * (1. - v.abs()) + v.max(0.);
        grad.add_color_stop_rgba(
            t,
            f(r),
            f(g),
            f(b),
            if matches!(finish, 2 | 3) { 0.78 } else { 1. },
        )
    }
    if depth && let Ok(path) = c.copy_path() {
        let _ = c.save();
        c.set_source_rgba(r * 0.65, g * 0.65, b * 0.65, 0.48);
        for i in (1..=5).rev() {
            let _ = c.save();
            c.translate(i as f64 * 0.55, i as f64);
            c.new_path();
            c.append_path(&path);
            let _ = c.fill();
            let _ = c.restore();
        }
        let _ = c.restore();
        c.append_path(&path)
    }
    let _ = c.set_source(&grad);
    let _ = c.fill_preserve();
    c.set_source_rgba(r, g, b, 0.75);
    c.set_line_width(0.8);
    let _ = c.stroke();
}
fn text(c: &C, t: &str, x: f64, y: f64, size: f64, max: f64, center: bool) {
    let l = pangocairo::functions::create_layout(c);
    l.set_single_paragraph_mode(true);
    l.set_text(t);
    let mut f =
        gtk::pango::FontDescription::from_string(if size >= 16. { "Sans Bold" } else { "Sans" });
    f.set_absolute_size(size * 1024.);
    l.set_font_description(Some(&f));
    l.set_width((max * 1024.) as i32);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let w = l.pixel_size().0 as f64;
    color(c, if size >= 16. { "#172839" } else { "#435668" });
    c.move_to(if center { x - w / 2. } else { x }, y);
    pangocairo::functions::show_layout(c, &l)
}
fn number(n: f64) -> String {
    if n.abs() >= 1e6 {
        format!("{n:.1e}")
    } else {
        format!("{n:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    }
}
fn sector(c: &C, x: f64, y: f64, r: f64, a: f64, b: f64, ring: bool) {
    c.new_sub_path();
    c.arc(x, y, r, a, b);
    if ring {
        c.arc_negative(x, y, r * 0.58, b, a)
    } else {
        c.line_to(x, y)
    }
    c.close_path()
}
