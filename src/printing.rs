use super::*;
use records::Block;
const NAME: &str = "_xlnm.Print_Area";
fn defined(m: &Book, s: u32) -> Option<String> {
    m.get_defined_name_list()
        .into_iter()
        .find(|(name, i, _)| *i == Some(s) && name.eq_ignore_ascii_case(NAME))
        .map(|x| x.2)
}
fn parse_area(t: &str, s: u32) -> Option<Area> {
    if t.matches('!').count() > 1 {
        return None;
    }
    let t = t.rsplit('!').next()?.replace('$', "");
    let (a, b) = t.split_once(':').unwrap_or((&t, &t));
    let (r, c) = parse(a)?;
    let (x, y) = parse(b)?;
    (x >= r && y >= c).then(|| area(s, r, c, x - r + 1, y - c + 1))
}
fn set_area(m: &mut Book, a: &Area, clear: bool) -> Res<()> {
    let s = a.sheet;
    let scope = Some(s);
    if clear {
        return m.delete_defined_name(NAME, scope);
    }
    let name = m.get_model().workbook.worksheets[s as usize]
        .name
        .replace(char::from(39), "''");
    let range = format!(
        "'{name}'!${}${}:${}${}",
        col(a.column),
        a.row,
        col(a.column + a.width - 1),
        a.row + a.height - 1
    );
    if defined(m, s).is_some() {
        m.update_defined_name(NAME, scope, NAME, scope, &range)
    } else {
        m.new_defined_name(NAME, scope, &range)
    }
}
