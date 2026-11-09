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
    fn valid(&self) -> bool {
        let b = self.data;
        let field = |c: i32| (b.left..=b.right).contains(&c);
        b.top > 0
            && b.bottom <= ROWS
            && b.bottom > b.top
            && b.left > 0
            && b.right <= COLS
            && b.right > b.left
            && b.right - b.left < 256
            && self.op < OPS.len()
            && field(self.row)
            && field(self.measure)
            && self.column.is_none_or(|c| field(c) && c != self.row)
            && self.filter.as_ref().is_none_or(|(c, _)| field(*c))
            && check(&b.range(0)).is_ok()
            && self.height >= 0
            && self.width >= 0
            && self.height <= ROWS
            && self.width <= COLS
            && self.height as usize * self.width as usize <= MAX_CELLS
    }
    pub fn adjust(&mut self, rows: bool, insert: bool, at: i32, n: i32) -> bool {
        let shift = |v: &mut i32| {
            if *v >= at {
                if !insert && *v < at + n {
                    return false;
                }
                *v += if insert { n } else { -n };
            }
            true
        };
        if !rows {
            for c in [
                Some(&mut self.row),
                self.column.as_mut(),
                Some(&mut self.measure),
                self.filter.as_mut().map(|p| &mut p.0),
            ]
            .into_iter()
            .flatten()
            {
                if !shift(c) {
                    return false;
                }
            }
        }
        let (lo, hi) = if rows {
            (&mut self.data.top, &mut self.data.bottom)
        } else {
            (&mut self.data.left, &mut self.data.right)
        };
        if !shift(lo) {
            return false;
        }
        if !shift(hi) {
            *hi = at - 1
        }
        self.valid()
    }
}
