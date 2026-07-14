use super::*;
use gtk::cairo::Context;
use ironcalc::base::types::{Color, HorizontalAlignment as Align};
const X: f64 = 52.;
const Y: f64 = 29.;
type Axis = Vec<(i32, f64, f64)>;
fn axis(start: i32, limit: i32, offset: f64, size: f64, dim: impl Fn(i32) -> f64) -> Axis {
    let mut v = vec![];
    let mut x = offset;
    for i in start..=limit {
        if x >= size {
            break;
        }
        let n = dim(i);
        if n <= 0. {
            if i - start > 10000 {
                break;
            }
            continue;
        }
        v.push((i, x, n));
        x += n;
    }
    v
}
fn color(cr: &Context, s: &str) {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    cr.set_source_rgb(
        ((n >> 16) & 255) as f64 / 255.,
        ((n >> 8) & 255) as f64 / 255.,
        (n & 255) as f64 / 255.,
    );
}
fn rect(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();
}
fn ink(m: &Book, c: &Color, default: &str) -> String {
    if matches!(c, Color::None) {
        default.into()
    } else {
        m.resolve_color(c)
    }
}
impl Ui {
    fn axes(&self) -> (Axis, Axis) {
        let m = self.book.borrow();
        let s = self.sheet.get();
        let z = self.zoom.get();
        let cols = axis(
            self.h.value() as i32,
            COLS,
            X,
            self.grid.width() as f64,
            |c| (m.get_column_width(s, c).unwrap_or(90.) * z).round(),
        );
        let rows = axis(
            self.v.value() as i32,
            ROWS,
            Y,
            self.grid.height() as f64,
            |r| (m.get_row_height(s, r).unwrap_or(25.) * z).round(),
        );
        (cols, rows)
    }
    pub fn reveal(&self, (r, c): Pos) {
        let (cols, rows) = self.axes();
        for (n, v, adj, size) in [
            (c, cols, &self.h, self.grid.width()),
            (r, rows, &self.v, self.grid.height()),
        ] {
            if n < adj.value() as i32 {
                adj.set_value(n as f64)
            } else if !v.iter().any(|(i, x, w)| *i == n && x + w <= size as f64) {
                adj.set_value((n - v.len() as i32 + 2).clamp(1, n) as f64);
            }
        }
    }
    fn hit(&self, x: f64, y: f64) -> Pos {
        let (cols, rows) = self.axes();
        let find = |a: Axis, p: f64| {
            a.into_iter()
                .find(|(_, t, w)| p >= *t && p < t + w)
                .map(|v| v.0)
                .unwrap_or(0)
        };
        (find(rows, y), find(cols, x))
    }
}
