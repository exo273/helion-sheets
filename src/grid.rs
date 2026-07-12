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
