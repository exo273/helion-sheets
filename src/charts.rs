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
pub fn render(c: &C, ch: &Chart, points: &[Point]) {
    let _ = c.save();
    rounded(c, 0., 0., W, H, 13.);
    color(c, "#ffffff");
    let _ = c.fill_preserve();
    color(c, "#d6e0e5");
    c.set_line_width(1.);
    let _ = c.stroke();
    text(c, &ch.title, 22., 14., 18., W - 40., false);
    if let Err(e) = ch.check(points) {
        text(c, &e, W / 2., 120., 14., W - 42., true);
        let _ = c.restore();
        return;
    }
    let colors = COLORS[ch.palette];
    let count = points.len();
    let n = count as f64;
    if ch.kind >= 3 {
        let total = points.iter().filter_map(|v| v.1).sum::<f64>();
        let mut a = -FRAC_PI_2;
        for (i, (name, v)) in points.iter().enumerate() {
            let part = v.unwrap_or_default() / total;
            if part > 0. {
                let b = a + TAU * part;
                let gap = (part * 0.18).min(0.014);
                sector(c, 143., 151., 96., a + gap, b - gap, ch.kind == 4);
                coat(c, colors[i % 6], ch.finish, ch.depth);
                a = b
            }
            if i < 8 {
                let y = 52. + 25. * i as f64;
                rounded(c, 282., y + 3., 11., 11., 3.);
                color(c, colors[i % 6]);
                let _ = c.fill();
                text(
                    c,
                    name,
                    302.,
                    y,
                    12.,
                    if ch.labels { 145. } else { 205. },
                    false,
                );
                if ch.labels {
                    text(
                        c,
                        &format!("{:.1} %", 100. * part),
                        452.,
                        y,
                        12.,
                        68.,
                        false,
                    )
                }
            }
        }
        if count > 8 {
            text(
                c,
                &format!("+ {} categorías", count - 8),
                301.,
                251.,
                11.,
                160.,
                false,
            )
        }
    } else {
        let lo = points.iter().filter_map(|v| v.1).fold(0., f64::min);
        let mut hi = points.iter().filter_map(|v| v.1).fold(0., f64::max);
        if hi == lo {
            hi = 1.
        }
        let frac = |v: f64| (v - lo) / (hi - lo);
        let horizontal = ch.kind == 1;
        let left = if horizontal { 112. } else { 68. };
        let span = W - left - 42.;
        let h = 174.;
        let base = 233.;
        let px = |v: f64| left + frac(v) * span;
        let py = |v: f64| base - h * frac(v);
        for i in 0..=4 {
            let v = lo + (hi - lo) * i as f64 / 4.;
            if horizontal {
                c.move_to(px(v), 49.);
                c.line_to(px(v), base)
            } else {
                c.move_to(left, py(v));
                c.line_to(left + span, py(v))
            }
            color(c, "#dfe7ee");
            c.set_line_width(1.);
            let _ = c.stroke();
            if horizontal {
                text(c, &number(v), px(v), 245., 11., 70., true)
            } else {
                text(c, &number(v), 34., py(v) - 7., 11., 60., true)
            }
        }
        let step = if horizontal { h / n } else { span / n };
        let stride = count.div_ceil(if horizontal { 10 } else { 8 });
        let mut last = None;
        for (i, (name, v)) in points.iter().enumerate() {
            let x = left + step * (i as f64 + 0.5);
            let y = base - h + step * (i as f64 + 0.5);
            if i % stride == 0 {
                if horizontal {
                    text(c, name, 14., y - 8., 11., 92., false)
                } else {
                    text(
                        c,
                        name,
                        x,
                        247.,
                        11.,
                        (step * stride as f64 - 4.).max(15.),
                        true,
                    )
                }
            }
            let Some(v) = *v else {
                last = None;
                continue;
            };
            let w = (step * 0.62).clamp(0.3, 62.);
            if horizontal {
                rounded(
                    c,
                    px(v).min(px(0.)),
                    y - w / 2.,
                    (px(v) - px(0.)).abs(),
                    w,
                    4.,
                );
                coat(c, colors[i % 6], ch.finish, ch.depth);
                if ch.labels && i % stride == 0 {
                    text(c, &number(v), px(v) + 5., y - 8., 11., 48., false)
                }
            } else {
                if ch.kind == 2 {
                    if let Some((a, b)) = last {
                        c.move_to(a, b);
                        c.line_to(x, py(v));
                        color(c, colors[0]);
                        c.set_line_width(3.);
                        let _ = c.stroke();
                    }
                    last = Some((x, py(v)));
                    c.arc(x, py(v), 4., 0., TAU);
                    coat(c, colors[0], ch.finish, false)
                } else {
                    rounded(
                        c,
                        x - w / 2.,
                        py(v).min(py(0.)),
                        w,
                        (py(v) - py(0.)).abs(),
                        5.,
                    );
                    coat(c, colors[i % 6], ch.finish, ch.depth)
                }
                if ch.labels && i % stride == 0 {
                    text(c, &number(v), x, py(v) - 18., 11., 60., true)
                }
            }
        }
    }
    let _ = c.restore();
}
fn glyph(c: &C, k: usize) {
    let colors = COLORS[0];
    if k >= 3 {
        for (i, ink) in colors.iter().take(3).enumerate() {
            let a = i as f64 * TAU / 3.;
            sector(c, 38., 19., 17., a, a + TAU / 3. - 0.08, k == 4);
            color(c, ink);
            let _ = c.fill();
        }
        return;
    }
    for (i, h) in [12., 30., 20., 34.].iter().enumerate() {
        let x = 10. + i as f64 * 15.;
        if k == 2 {
            if i == 0 {
                c.move_to(x, 37. - h)
            } else {
                c.line_to(x, 37. - h)
            }
            continue;
        }
        if k == 1 {
            rounded(c, 8., 2. + i as f64 * 9., h * 1.6, 6., 2.)
        } else {
            rounded(c, x, 37. - h, 11., *h, 2.)
        }
        color(c, colors[i]);
        let _ = c.fill();
    }
    if k == 2 {
        color(c, colors[0]);
        c.set_line_width(3.);
        let _ = c.stroke();
    }
}
