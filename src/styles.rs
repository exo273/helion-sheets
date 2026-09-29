use super::*;
use crate::tools::{apply, dialog, dropdown};
use gtk::cairo::{Context, LinearGradient};
use ironcalc::base::{
    cf_types::{CfRuleInput as Rule, Cfvo, ColorScaleThreshold, ValueOperator},
    types::{Color, Dxf, Fill},
};
pub fn rgb(s: &str) -> (f64, f64, f64) {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or_default();
    let part = |shift: u32| ((n >> shift) & 255) as f64 / 255.;
    (part(16), part(8), part(0))
}
pub fn contrast(s: &str) -> &'static str {
    let (r, g, b) = rgb(s);
    if 0.299 * r + 0.587 * g + 0.114 * b > 0.55 {
        "#172333"
    } else {
        "#ffffff"
    }
}
pub fn bar(
    cr: &Context,
    (x, y, w, h): (f64, f64, f64, f64),
    tone: &str,
    gradient: bool,
    negative: bool,
) {
    if w <= 0. || h <= 0. {
        return;
    }
    let (r, g, b) = rgb(tone);
    let f = if negative { x + w } else { x };
    let t = if negative { x } else { x + w };
    let grad = LinearGradient::new(f, y, t, y);
    grad.add_color_stop_rgba(0., r, g, b, 0.65);
    grad.add_color_stop_rgba(1., r, g, b, if gradient { 0.14 } else { 0.65 });
    let _ = cr.set_source(&grad);
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();
}
