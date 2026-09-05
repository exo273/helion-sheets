// IronCalc handles the workbook. Supplement worksheet XML with range rules and value filters.
use super::*;
use crate::records::{Block, Filter, Rule};
use roxmltree::Document;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn span(b: Block) -> String {
    format!("{}:{}", addr(b.top, b.left), addr(b.bottom, b.right))
}
fn block(t: &str) -> Option<Block> {
    let t = t.replace('$', "");
    let (a, b) = t.split_once(':').unwrap_or((&t, &t));
    let (top, left) = parse(a)?;
    let (bottom, right) = parse(b)?;
    (top <= bottom && left <= right).then_some(Block {
        top,
        left,
        bottom,
        right,
    })
}
