// ODF style maps attach to cell styles. Keep Calc's range representation
// when materialising blank cells or mixing priorities would change semantics.
use super::*;
use crate::records::Block;
pub(in crate::ods) fn export(book: &Book, s: u32, defs: &mut String) -> Option<(Block, String)> {
    let mut range = None;
    let mut named = String::new();
    let mut maps = String::new();
    for view in book.get_conditional_formatting_list(s).ok()? {
        let (sheet, b) = ranges::range(book, s, &view.range)?;
        if sheet != s
            || b.left != b.right
            || b.bottom - b.top > 65535
            || range.is_some_and(|r| r != b)
        {
            return None;
        }
        if range.is_none() {
            let ws = &book.get_model().workbook.worksheets[s as usize];
            for r in b.top..=b.bottom {
                ws.cell(r, b.left)?;
            }
            range = Some(b);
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
        maps += &format!(
            r#"<style:map style:condition="{}" style:apply-style-name="Cond{s}x{}" style:base-cell-address="{base}"/>"#,
            esc(&condition),
            view.index
        );
    }
    let b = range?;
    *defs += &named;
    Some((b, maps))
}

#[derive(Default)]
pub(in crate::ods) struct Import {
    styles: HashMap<String, Vec<Input>>,
    runs: Vec<(u32, Block, String)>,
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
        if let Some((sheet, prev, key)) = self.runs.last_mut()
            && *sheet == s
            && key == name
            && prev.left == b.left
            && prev.right == b.right
            && prev.bottom + 1 == b.top
        {
            prev.bottom = b.bottom;
        } else {
            if self.runs.len() >= 65536 {
                return Err("ODS · style maps".into());
            }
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
