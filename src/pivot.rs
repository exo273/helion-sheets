use super::*;
use records::Block;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
const OPS: [&str; 5] = ["Suma", "Recuento", "Promedio", "Mínimo", "Máximo"];
const MAX_CELLS: usize = 50000;
