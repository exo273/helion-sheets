//! Static inspection only. No VBA runtime, COM bridge or evaluation of source.
use super::*;
use std::io::{Cursor, Read, Seek};

const LIMIT_BYTES: u64 = 8 * 1024 * 1024;
#[derive(Clone)]
pub struct Module {
    name: String,
    source: String,
}
pub type Project = Res<std::sync::Arc<[Module]>>;
fn limited(r: impl Read) -> Res<Vec<u8>> {
    let mut b = Vec::new();
    r.take(LIMIT_BYTES + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT_BYTES {
        return Err("El módulo o proyecto supera 8 MiB.".into());
    }
    Ok(b)
}
