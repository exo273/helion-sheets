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
}
