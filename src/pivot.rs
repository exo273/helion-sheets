use super::*;
use records::Block;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
const OPS: [&str; 5] = ["Suma", "Recuento", "Promedio", "Mínimo", "Máximo"];
const MAX_CELLS: usize = 50000;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub source: u32,
    data: Block,
    row: i32,
    column: Option<i32>,
    measure: i32,
    op: usize,
    filter: Option<(i32, String)>,
    visible: bool,
    totals: bool,
    pub height: i32,
    pub width: i32,
}
impl Spec {
    fn sheet(&self, m: &Book) -> Res<u32> {
        m.get_model()
            .workbook
            .worksheets
            .iter()
            .position(|v| v.sheet_id == self.source)
            .map(|v| v as u32)
            .ok_or_else(|| "No se encontró la hoja de origen".into())
    }
}
