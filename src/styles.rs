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
