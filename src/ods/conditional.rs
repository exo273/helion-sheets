// Calc stores conditional formats in its extended ODF namespace.
use super::*;
use ironcalc::base::{
    cf_types::{
        CfRule as Stored, CfRuleInput as Input, Cfvo, ColorScaleThreshold, TextOperator,
        ValueOperator as Op,
    },
    types::{Dxf, DxfFont},
};
const OPS: [(&str, Op); 6] = [
    (">=", Op::GreaterThanOrEqual),
    ("<=", Op::LessThanOrEqual),
    ("!=", Op::NotEqual),
    ("=", Op::Equal),
    (">", Op::GreaterThan),
    ("<", Op::LessThan),
];
fn color(c: &Color) -> Option<&str> {
    match c {
        Color::Rgb(s) => Some(s),
        _ => None,
    }
}
fn number(s: &str) -> Option<f64> {
    s.trim_start_matches('=')
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}
fn stop(v: &Cfvo) -> Option<(&'static str, String)> {
    let (kind, number) = match v {
        Cfvo::Min => ("minimum", 0.),
        Cfvo::Max => ("maximum", 0.),
        Cfvo::Number(x) => ("number", *x),
        Cfvo::Percent(x) => ("percent", *x),
        Cfvo::Percentile(x) => ("percentile", *x),
        Cfvo::Formula(raw) => {
            let of = formula(raw, true).ok()?;
            return Some(("formula", esc(of.strip_prefix("of:")?)));
        }
    };
    Some((kind, number.to_string()))
}
const TEXT_OPS: [(&str, TextOperator); 4] = [
    ("contains-text", TextOperator::Contains),
    ("not-contains-text", TextOperator::DoesNotContain),
    ("begins-with", TextOperator::BeginsWith),
    ("ends-with", TextOperator::EndsWith),
];
fn text_rule(v: &str) -> Option<(TextOperator, String)> {
    let (name, rest) = v.split_once('(')?;
    let op = TEXT_OPS.iter().find(|(k, _)| *k == name)?.1.clone();
    let body = rest.strip_prefix('"')?.strip_suffix("\")")?;
    let value = body.replace("\"\"", "\"");
    (value.replace('"', "\"\"") == body).then_some((op, value))
}
fn rule_xml(
    book: &Book,
    s: u32,
    i: usize,
    rule: &Stored,
    base: &str,
    defs: &mut String,
) -> Option<String> {
    match rule {
        Stored::ColorScale { thresholds } => {
            let mut xml = "<calcext:color-scale>".to_owned();
            for t in thresholds {
                let (ty, v) = stop(&t.cfvo)?;
                xml += &format!(
                    r#"<calcext:color-scale-entry calcext:type="{ty}" calcext:value="{v}" calcext:color="{}"/>"#,
                    esc(color(&t.color)?)
                );
            }
            Some(xml + "</calcext:color-scale>")
        }
        Stored::DataBar {
            min,
            max,
            positive_color,
            negative_color,
            is_gradient,
            show_value,
            ..
        } => {
            let mut xml = format!(
                r#"<calcext:data-bar calcext:positive-color="{}" calcext:negative-color="{}" calcext:gradient="{is_gradient}" calcext:show-value="{show_value}">"#,
                esc(color(positive_color)?),
                esc(color(negative_color)?)
            );
            for (limit, auto) in [(min, "auto-minimum"), (max, "auto-maximum")] {
                let (ty, v) = if let Some(x) = limit {
                    stop(x)?
                } else {
                    (auto, "0".into())
                };
                xml += &format!(
                    r#"<calcext:formatting-entry calcext:type="{ty}" calcext:value="{v}"/>"#
                );
            }
            Some(xml + "</calcext:data-bar>")
        }
        Stored::CellIs { .. } | Stored::DuplicateValues { .. } | Stored::Text { .. } => {
            let condition = if let Stored::CellIs {
                operator, formula, ..
            } = rule
            {
                let sign = OPS.iter().find(|(_, op)| op == operator)?.0;
                format!("{sign}{}", number(formula)?)
            } else if let Stored::Text {
                operator, value, ..
            } = rule
            {
                let op = TEXT_OPS.iter().find(|(_, o)| o == operator)?.0;
                format!(r#"{op}("{}")"#, value.replace('"', "\"\""))
            } else {
                "duplicate".into()
            };
            let dxf = book
                .get_dxf_for_conditional_formatting(s, i as u32)
                .ok()??;
            let mut props = String::new();
            if let Some(bg) = dxf.fill.as_ref().and_then(|f| color(&f.color)) {
                props += &format!(
                    r#"<style:table-cell-properties fo:background-color="{}"/>"#,
                    esc(bg)
                );
            }
            if let Some(ink) = dxf.font.as_ref().and_then(|f| color(&f.color)) {
                props += &format!(r#"<style:text-properties fo:color="{}"/>"#, esc(ink));
            }
            if props.is_empty() {
                return None;
            }
            let style = format!("Cond{s}x{i}");
            *defs += &format!(
                r#"<style:style style:name="{style}" style:family="table-cell">{props}</style:style>"#
            );
            Some(format!(
                r#"<calcext:condition calcext:apply-style-name="{style}" calcext:value="{}" calcext:base-cell-address="{base}"/>"#,
                esc(&condition)
            ))
        }
        _ => None,
    }
}
pub(super) fn write(book: &Book, s: u32, defs: &mut String) -> Res<String> {
    let mut xml = String::new();
    for view in book.get_conditional_formatting_list(s)? {
        for piece in view.range.split_whitespace() {
            let Some((sheet, b)) = ranges::range(book, s, piece) else {
                continue;
            };
            if sheet != s {
                continue;
            }
            let target = esc(&ranges::address(book, s, b));
            let Some(inner) = rule_xml(
                book,
                s,
                view.index,
                match &view.cf_rule {
                    // OpenFormula needs internal function names and decimal points.
                    Stored::ColorScale { .. } | Stored::DataBar { .. } => {
                        &book.get_model().workbook.worksheets[s as usize].conditional_formatting
                            [view.index]
                            .cf_rule
                    }
                    v => v,
                },
                target.split(':').next().unwrap(),
                defs,
            ) else {
                continue;
            };
            xml += &format!(
                r#"<calcext:conditional-format calcext:target-range-address="{target}">{inner}</calcext:conditional-format>"#
            );
        }
    }
    Ok(if xml.is_empty() {
        xml
    } else {
        format!(
            r#"<calcext:conditional-formats xmlns:calcext="urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0">{xml}</calcext:conditional-formats>"#
        )
    })
}
pub(super) fn styles(defs: String, pages: String, font: Option<&DefaultFont>) -> String {
    if defs.is_empty() && pages.is_empty() && font.is_none() {
        return defs;
    }
    let (faces, default) = font.map(DefaultFont::xml).unwrap_or_default();
    format!(
        r#"<office:document-styles xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.3">{faces}<office:styles>{default}{defs}</office:styles>{pages}</office:document-styles>"#
    )
}
fn threshold(n: Node) -> Option<Cfvo> {
    let v = || number(attr(n, "value"));
    Some(match attr(n, "type") {
        "minimum" => Cfvo::Min,
        "maximum" => Cfvo::Max,
        "number" => Cfvo::Number(v()?),
        "percent" => Cfvo::Percent(v()?),
        "percentile" => Cfvo::Percentile(v()?),
        "formula" => Cfvo::Formula(formula(attr(n, "value"), false).ok()?),
        _ => return None,
    })
}
fn decode(n: Node, formats: &HashMap<String, Style>) -> Option<Input> {
    match n.tag_name().name() {
        "color-scale" => {
            let thresholds = n
                .children()
                .filter(Node::is_element)
                .map(|e| {
                    Some(ColorScaleThreshold {
                        cfvo: threshold(e)?,
                        color: Color::from_rgb(attr(e, "color")).ok()?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            (2..=3)
                .contains(&thresholds.len())
                .then_some(Input::ColorScale { thresholds })
        }
        "data-bar" => {
            let mut entries = n.children().filter(|e| e.has_tag_name("formatting-entry"));
            let limit = |e: Node| {
                if attr(e, "type").starts_with("auto-") {
                    Some(None)
                } else {
                    threshold(e).map(Some)
                }
            };
            Some(Input::DataBar {
                min: limit(entries.next()?)?,
                max: limit(entries.next()?)?,
                positive_color: Color::from_rgb(attr(n, "positive-color")).ok()?,
                negative_color: Color::from_rgb(attr(n, "negative-color"))
                    .unwrap_or(Color::Rgb("#E85959".into())),
                is_gradient: attr(n, "gradient") != "false",
                show_value: attr(n, "show-value") != "false",
            })
        }
        "condition" => {
            let style = formats.get(attr(n, "apply-style-name"))?;
            let format = Dxf {
                fill: color(&style.fill.color).map(|_| style.fill.clone()),
                font: color(&style.font.color).map(|_| DxfFont {
                    color: style.font.color.clone(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let v = attr(n, "value");
            if let Some((operator, value)) = text_rule(v) {
                return Some(Input::Text {
                    operator,
                    value,
                    format,
                    stop_if_true: false,
                });
            }
            if v == "duplicate" {
                return Some(Input::DuplicateValues {
                    format,
                    stop_if_true: false,
                });
            }
            let (sign, op) = OPS.iter().find(|(sign, _)| v.starts_with(sign))?;
            Some(Input::CellIs {
                operator: op.clone(),
                formula: number(&v[sign.len()..])?.to_string().replace('.', ","),
                formula2: None,
                format,
                stop_if_true: false,
            })
        }
        _ => None,
    }
}
pub(super) fn load(
    book: &mut Book,
    s: u32,
    table: Node,
    formats: &HashMap<String, Style>,
) -> Res<()> {
    let mut missing = false;
    for n in table
        .descendants()
        .filter(|n| n.has_tag_name("conditional-format"))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let Some((sheet, b)) = ranges::range(book, s, attr(n, "target-range-address")) else {
            missing = true;
            continue;
        };
        if sheet != s {
            missing = true;
            continue;
        }
        let span = crate::styles::range(&b.range(s));
        for entry in n
            .children()
            .filter(Node::is_element)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            if let Some(mut rule) = decode(entry, formats) {
                let localize = |v: &mut Cfvo| {
                    if let Cfvo::Formula(raw) = v {
                        *raw = crate::formulas::translate(book, s, (1, 1), raw);
                    }
                };
                match &mut rule {
                    Input::ColorScale { thresholds } => {
                        for stop in thresholds {
                            localize(&mut stop.cfvo)
                        }
                    }
                    Input::DataBar { min, max, .. } => {
                        for v in min.iter_mut().chain(max) {
                            localize(v)
                        }
                    }
                    _ => (),
                }
                book.add_conditional_formatting(s, &span, rule)?;
            } else {
                missing = true;
            }
        }
    }
    if missing && !book.compatibility.contains(&tr("Formato condicional")) {
        book.compatibility.push(tr("Formato condicional"));
    }
    Ok(())
}
#[test]
fn dynamic_styles() {
    let mut b = overview().unwrap();
    for (i, c) in [(3, 5), (5, 2)] {
        crate::styles::conditional_rule(
            &mut b,
            &area(0, 2, c, 8, 1),
            Some(crate::styles::rule(i, 1, "50.5").unwrap()),
        )
        .unwrap();
    }
    let bytes = encode(&b).unwrap();
    assert!(
        unpack(&bytes, "spreadsheet")
            .unwrap()
            .1
            .contains("&gt;50.5")
    );
    if let Some(d) = std::env::var_os("HELION_INTEROP") {
        std::fs::write(std::path::Path::new(&d).join("conditional.ods"), &bytes).unwrap();
    }
    let mut copy = read(&bytes, &|_| Ok(())).unwrap();
    assert_eq!(copy.get_conditional_formatting_list(0).unwrap().len(), 4);
    let style = |b: &Book, c| b.get_model().get_extended_style_for_cell(0, 2, c).unwrap();
    assert!(style(&copy, 6).data_bar.is_some());
    for c in [2, 4] {
        assert_ne!(
            style(&copy, c).style.fill,
            copy.get_cell_style(0, 2, c).unwrap().fill
        );
    }
    assert_eq!(
        style(&copy, 5).style.fill,
        copy.get_cell_style(0, 2, 5).unwrap().fill
    );
    copy.set_user_input(0, 2, 5, "50,25").unwrap();
    assert_eq!(
        style(&copy, 5).style.fill,
        copy.get_cell_style(0, 2, 5).unwrap().fill
    );
    copy.set_user_input(0, 2, 5, "51").unwrap();
    assert_ne!(
        style(&copy, 5).style.fill,
        copy.get_cell_style(0, 2, 5).unwrap().fill
    );
}

#[test]
fn text_conditions_keep_literal_and_color() {
    let mut b = orders().unwrap();
    let literal = "Tea & \"mint\"";
    let ink = Color::from_rgb("#006600").unwrap();
    let format = Dxf {
        font: Some(DxfFont {
            color: ink.clone(),
            ..Default::default()
        }),
        ..Default::default()
    };
    b.add_conditional_formatting(
        0,
        "A1:A4",
        Input::Text {
            operator: TextOperator::Contains,
            value: literal.into(),
            format,
            stop_if_true: false,
        },
    )
    .unwrap();
    let mut copy = read(&encode(&b).unwrap(), &|_| Ok(())).unwrap();
    copy.set_user_input(0, 2, 1, literal).unwrap();
    let current = copy
        .get_model()
        .get_extended_style_for_cell(0, 2, 1)
        .unwrap();
    assert_eq!(current.style.font.color, ink);
    copy.set_user_input(0, 2, 1, "Coffee").unwrap();
    assert_ne!(
        copy.get_model()
            .get_extended_style_for_cell(0, 2, 1)
            .unwrap()
            .style
            .font
            .color,
        ink
    );
    for (key, op) in TEXT_OPS {
        let (actual, value) = text_rule(&format!("{key}(\"X\")")).unwrap();
        assert_eq!(actual, op);
        assert_eq!(value, "X");
    }
}

#[test]
fn scale_formula_survives_localized_roundtrip() {
    let mut b = orders().unwrap();
    let rule = Input::ColorScale {
        thresholds: vec![
            ColorScaleThreshold {
                cfvo: Cfvo::Min,
                color: Color::from_rgb("#000000").unwrap(),
            },
            ColorScaleThreshold {
                cfvo: Cfvo::Formula("=2*A1+3".into()),
                color: Color::from_rgb("#0000ff").unwrap(),
            },
        ],
    };
    b.add_conditional_formatting(0, "B2:B5", rule).unwrap();
    for _ in 0..2 {
        let bytes = encode(&b).unwrap();
        assert!(
            unpack(&bytes, "spreadsheet")
                .unwrap()
                .1
                .contains("=2*[.A1]+3")
        );
        b = read(&bytes, &|_| Ok(())).unwrap();
    }
}
