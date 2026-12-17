//! Translate statements into a line-numbered reading guide. Expressions stay verbatim.
use super::*;
use regex::Regex;
use std::{fmt::Write, sync::LazyLock};

static CELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?ix)^((?:(?:[a-z_]\w*)\s*\.\s*)?(?:(?:WorkSheets|Sheets)\s*\(\s*(?:"(?:[^"]|"")*"|\d+)\s*\)\s*\.\s*)?)"#,
        r#"(?:Range\s*\(\s*"([^"]+)"\s*\)|Cells\s*\(\s*(\d+)\s*,\s*(\d+)\s*\))"#,
        r#"\s*(?:\.\s*([a-z.0-9]+))?\s*(?:=\s*(.+))?$"#
    ))
    .unwrap()
});
static ROUTINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:public|private|friend|static)\s+)*(sub|function)\s+(.+)$").unwrap()
});
