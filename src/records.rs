use super::*;
use ironcalc::base::{UserModel, expressions::types::CellReferenceIndex};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    ops::{Deref, DerefMut},
};
#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    List(Vec<String>),
    Between(bool, f64, f64),
}
impl Rule {
    pub fn accepts(&self, text: &str) -> bool {
        if text.is_empty() {
            return true;
        }
        match self {
            Rule::List(v) => v.iter().any(|s| s.to_lowercase() == text.to_lowercase()),
            Rule::Between(whole, lo, hi) => text
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .is_ok_and(|n| n >= *lo && n <= *hi && (!whole || n.fract() == 0.)),
        }
    }
    pub fn message(&self) -> String {
        match self {
            Rule::List(_) => "Elige un valor de la lista".into(),
            Rule::Between(whole, a, b) => format!(
                "Introduce un {} entre {a} y {b}",
                if *whole { "entero" } else { "número" }
            ),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}
impl Block {
    pub fn from(a: &Area) -> Self {
        Self {
            top: a.row,
            left: a.column,
            bottom: a.row + a.height - 1,
            right: a.column + a.width - 1,
        }
    }
    pub fn contains(self, r: i32, c: i32) -> bool {
        r >= self.top && r <= self.bottom && c >= self.left && c <= self.right
    }
}
