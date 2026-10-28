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

#[test]
fn print_range() {
    let mut m = overview().unwrap();
    let a = area(0, 2, 1, 8, 5);
    set_area(&mut m, &a, false).unwrap();
    let mut m = decode(&encode(&m).unwrap()).unwrap();
    let t = defined(&m, 0).unwrap();
    eprintln!("área {t}");
    assert_eq!(Block::from(&parse_area(&t, 0).unwrap()), Block::from(&a));
    set_area(&mut m, &area(0, 1, 1, 2, 2), false).unwrap();
    set_area(&mut m, &a, true).unwrap();
    assert!(defined(&m, 0).is_none());
}

use grid::Axis;
use gtk::cairo::Context;
const MM: f64 = 72. / 25.4;
const PAPER: [(&str, f64, f64); 6] = [
    ("A4", 210., 297.),
    ("Carta", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Oficio", 215.9, 330.2),
    ("A3", 297., 420.),
    ("A5", 148., 210.),
];
#[derive(Default, Clone, Copy)]
struct Options {
    paper: usize,
    landscape: bool,
    margin: f64,
    fit: u32,
    lines: bool,
    repeat: bool,
    numbers: bool,
    charts: bool,
}
struct Band {
    origin: f64,
    len: f64,
    cells: Axis,
}
fn bands(cells: Axis, total: f64, limit: f64) -> Vec<Band> {
    let mut out = vec![];
    let mut origin = 0.;
    let mut current = vec![];
    for (i, start, size) in cells {
        if start + size - origin > limit + 0.0001 && !current.is_empty() {
            out.push(Band {
                origin,
                len: start - origin,
                cells: std::mem::take(&mut current),
            });
            origin = start;
        }
        current.push((i, start - origin, size));
    }
    while total - origin > limit + 0.0001 {
        out.push(Band {
            origin,
            len: limit,
            cells: std::mem::take(&mut current),
        });
        origin += limit;
    }
    if total > origin {
        out.push(Band {
            origin,
            len: total - origin,
            cells: current,
        });
    }
    out
}
fn dimensions(from: i32, to: i32, dim: impl Fn(i32) -> f64) -> (Axis, f64) {
    let mut cells = vec![];
    let mut pos = 0.;
    for i in from..=to {
        let size = dim(i).round();
        if size > 0. && size.is_finite() {
            cells.push((i, pos, size));
            pos += size;
        }
    }
    (cells, pos)
}
fn offset(axis: &Axis, n: i32) -> Option<f64> {
    axis.get(axis.partition_point(|x| x.0 < n)).map(|x| x.1)
}
struct Plan {
    opt: Options,
    w: f64,
    h: f64,
    k: f64,
    x: Vec<Band>,
    y: Vec<Band>,
    header: Option<(i32, f64, f64)>,
    objects: Vec<(usize, f64, f64)>,
}
