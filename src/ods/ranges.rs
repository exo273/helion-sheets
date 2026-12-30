use super::*;
use crate::records::Block;

pub(crate) fn address(book: &Book, s: u32, b: Block) -> String {
    let sheet = &book.get_model().workbook.worksheets[s as usize].name;
    format!(
        "'{0}'.{1}:'{0}'.{2}",
        sheet.replace('\'', "''"),
        addr(b.top, b.left),
        addr(b.bottom, b.right)
    )
}
pub(crate) fn range(book: &Book, default: u32, input: &str) -> Option<(u32, Block)> {
    let cell = |part: &str, fallback: u32| {
        let (name, cell) = part.rsplit_once('.').unwrap_or(("", part));
        let s = if name.is_empty() {
            fallback
        } else {
            let name = name.strip_prefix('$').unwrap_or(name);
            let name = name
                .strip_prefix('\'')
                .and_then(|v| v.strip_suffix('\''))
                .unwrap_or(name)
                .replace("''", "'");
            book.get_model()
                .workbook
                .worksheets
                .iter()
                .position(|w| w.name == name)? as u32
        };
        let (r, c) = parse(&cell.replace('$', ""))?;
        Some((s, r, c))
    };
    let (a, b) = input.split_once(':').unwrap_or((input, input));
    let (s, top, left) = cell(a, default)?;
    let (end, bottom, right) = cell(b, s)?;
    (s == end && top <= bottom && left <= right).then_some((
        s,
        Block {
            top,
            left,
            bottom,
            right,
        },
    ))
}
