// ODF style maps attach to cell styles. Keep Calc's range representation
// when materialising blank cells or mixing priorities would change semantics.
use super::*;
use crate::records::Block;
#[derive(Default)]
pub(in crate::ods) struct Maps(std::collections::BTreeMap<(i32, i32), (i32, String)>);
impl Maps {
    pub(in crate::ods) fn at(&self, c: i32, r: i32) -> Option<(i32, &str)> {
        let ((_, top), (bottom, xml)) = self.0.range((c, 1)..=(c, r)).next_back()?;
        (r <= *bottom).then_some((*top, xml))
    }
}

pub(in crate::ods) fn export(book: &Book, s: u32, defs: &mut String) -> Option<Maps> {
    let mut ranges = Maps::default();
    let mut budget = 65536usize;
    let mut named = String::new();
    for view in book.get_conditional_formatting_list(s).ok()? {
        let (sheet, b) = ranges::range(book, s, &view.range)?;
        if sheet != s || b.left != b.right {
            return None;
        }
        let key = (b.left, b.top);
        if let Some((end, _)) = ranges.0.get(&key) {
            if *end != b.bottom {
                return None;
            }
        } else {
            // Keep overlapping targets in Calc's original priority chain.
            if ranges.at(b.left, b.top).is_some()
                || ranges.0.range(key..=(b.left, b.bottom)).next().is_some()
            {
                return None;
            }
            budget = budget.checked_sub((b.bottom - b.top + 1) as usize)?;
            let ws = &book.get_model().workbook.worksheets[s as usize];
            for r in b.top..=b.bottom {
                ws.cell(r, b.left)?;
            }
        }
        let condition = match &view.cf_rule {
            Stored::CellIs {
                operator, formula, ..
            } => {
                let sign = OPS.iter().find(|(_, op)| op == operator)?.0;
                format!("cell-content(){sign}{}", number(formula)?)
            }
            Stored::Text {
                operator: TextOperator::Contains,
                value,
                ..
            } if !value.is_empty() && value.is_ascii() && !value.chars().any(char::is_control) => {
                // FIND treats wildcards as literals. Relative references follow the range.
                contains(value, &addr(b.top, b.left))
            }
            _ => return None,
        };
        let base = esc(ranges::address(book, s, b).split(':').next()?);
        rule_xml(book, s, view.index, &view.cf_rule, &base, &mut named)?;
        let (_, maps) = ranges
            .0
            .entry(key)
            .or_insert_with(|| (b.bottom, String::new()));
        *maps += &format!(
            r#"<style:map style:condition="{}" style:apply-style-name="Cond{s}x{}" style:base-cell-address="{base}"/>"#,
            esc(&condition),
            view.index
        );
    }
    if ranges.0.is_empty() {
        return None;
    }
    *defs += &named;
    Some(ranges)
}

#[derive(Default)]
pub(in crate::ods) struct Import {
    styles: HashMap<String, Vec<Input>>,
    runs: Vec<(u32, Block, String)>,
    latest: HashMap<(u32, i32, i32), usize>,
    extended: HashMap<u32, Vec<(Block, Input)>>,
}
impl Import {
    pub(super) fn record(&mut self, s: u32, b: Block, rule: &Input) {
        if !self.runs.is_empty() {
            self.extended.entry(s).or_default().push((b, rule.clone()));
        }
    }
    pub(in crate::ods) fn collect(
        &mut self,
        doc: &Document,
        formats: &HashMap<String, Style>,
        fonts: &HashMap<String, DxfFont>,
    ) {
        for style in doc
            .descendants()
            .filter(|n| n.has_tag_name("style") && attr(*n, "family") == "table-cell")
        {
            let rules: Vec<_> = style
                .children()
                .filter(|n| n.has_tag_name("map"))
                .filter_map(|n| decode(n, formats, fonts))
                .collect();
            if !rules.is_empty() {
                self.styles.insert(attr(style, "name").into(), rules);
            }
        }
    }
    pub(in crate::ods) fn push(&mut self, s: u32, b: Block, name: &str) -> Res<()> {
        if !self.styles.contains_key(name) {
            return Ok(());
        }
        // Rows are interleaved across columns. Extend each vertical run independently.
        let columns = (s, b.left, b.right);
        if let Some(&index) = self.latest.get(&columns)
            && let (_, prev, key) = &mut self.runs[index]
            && key == name
            && prev.bottom + 1 == b.top
        {
            prev.bottom = b.bottom;
        } else {
            if self.runs.len() >= 65536 {
                return Err("ODS · style maps".into());
            }
            self.latest.insert(columns, self.runs.len());
            self.runs.push((s, b, name.into()));
        }
        Ok(())
    }
    pub(in crate::ods) fn apply(self, book: &mut Book) -> Res<()> {
        for (s, b, name) in self.runs {
            let span = crate::styles::range(&b.range(s));
            for rule in self.styles[&name].iter().rev() {
                // Calc can mirror a range rule in multiple alternating cell styles.
                // Keep distinct styles and maps outside the covered range.
                if self.extended.get(&s).is_some_and(|rules| {
                    rules.iter().any(|(area, existing)| {
                        area.contains(b.top, b.left)
                            && area.contains(b.bottom, b.right)
                            && existing == rule
                    })
                }) {
                    continue;
                }
                book.add_conditional_formatting(s, &span, rule.clone())?;
            }
        }
        Ok(())
    }
}

#[test]
fn numeric_maps_remain_live_and_scoped() {
    let mut b = orders().unwrap();
    for r in 2..=4 {
        b.set_user_input(0, r, 1, "1").unwrap();
    }
    b.add_conditional_formatting(
        0,
        "A2:A3",
        Input::CellIs {
            operator: Op::Equal,
            formula: "1".into(),
            formula2: None,
            format: Dxf {
                font: Some(DxfFont {
                    color: Color::from_rgb("#CC0033").unwrap(),
                    ..Default::default()
                }),
                ..Default::default()
            },
            stop_if_true: false,
        },
    )
    .unwrap();
    let red = |b: &Book, r| {
        b.get_model()
            .get_extended_style_for_cell(0, r, 1)
            .unwrap()
            .style
            .font
            .color
            == Color::from_rgb("#CC0033").unwrap()
    };
    for _ in 0..2 {
        let bytes = encode(&b).unwrap();
        let xml = unpack(&bytes, "spreadsheet").unwrap().1;
        assert!(xml.contains("cell-content()=1") && !xml.contains("calcext:condition"));
        b = read(&bytes, &|_| Ok(())).unwrap();
        assert!(red(&b, 2) && red(&b, 3) && !red(&b, 4));
        assert_eq!(b.get_conditional_formatting_list(0).unwrap().len(), 1);
    }
    b.set_user_input(0, 2, 1, "2").unwrap();
    assert!(!red(&b, 2) && red(&b, 3));
}

fn contains(value: &str, cell: &str) -> String {
    format!(
        r#"is-true-formula(ISNUMBER(FIND(LOWER("{}");LOWER([.{cell}]))))"#,
        value.replace('"', "\"\"")
    )
}

pub(super) fn literal(n: Node) -> Option<String> {
    let s = attr(n, "condition");
    let cell = attr(n, "base-cell-address").rsplit_once('.')?.1;
    parse(cell)?;
    let value = s
        .strip_prefix(r#"is-true-formula(ISNUMBER(FIND(LOWER(""#)?
        .strip_suffix(&format!(r#"");LOWER([.{cell}]))))"#))?
        .replace("\"\"", "\"");
    (contains(&value, cell) == s).then_some(value)
}

#[test]
fn distinct_targets_keep_their_own_maps() {
    let mut b = orders().unwrap();
    let add = |b: &mut Book, area: &str, value: &str| {
        b.add_conditional_formatting(
            0,
            area,
            Input::CellIs {
                operator: Op::Equal,
                formula: value.into(),
                formula2: None,
                format: Dxf {
                    font: Some(DxfFont {
                        color: Color::from_rgb("#CC0033").unwrap(),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                stop_if_true: false,
            },
        )
        .unwrap();
    };
    for r in 2..=6 {
        for c in 1..=2 {
            b.set_user_input(0, r, c, "1").unwrap();
        }
    }
    add(&mut b, "A2:A3", "1");
    add(&mut b, "A5:A6", "2");
    add(&mut b, "B2:B3", "3");
    for _ in 0..2 {
        let bytes = encode(&b).unwrap();
        let xml = unpack(&bytes, "spreadsheet").unwrap().1;
        assert!(!xml.contains("calcext:condition") && xml.contains("style:map"));
        if let Some(dir) = std::env::var_os("HELION_INTEROP") {
            std::fs::write(std::path::PathBuf::from(dir).join("disjoint.ods"), &bytes).unwrap();
        }
        b = read(&bytes, &|_| Ok(())).unwrap();
        let red = |r, c| {
            b.get_model()
                .get_extended_style_for_cell(0, r, c)
                .unwrap()
                .style
                .font
                .color
                == Color::from_rgb("#CC0033").unwrap()
        };
        assert!(red(2, 1) && !red(4, 1) && !red(5, 1) && !red(2, 2));
        assert_eq!(b.get_conditional_formatting_list(0).unwrap().len(), 3);
    }
    add(&mut b, "A3:A5", "4");
    assert!(export(&b, 0, &mut String::new()).is_none());
}
