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
