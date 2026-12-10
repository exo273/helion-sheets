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
