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
