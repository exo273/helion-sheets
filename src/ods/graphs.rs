use super::*;
use crate::{charts::Chart, records::Block};
const TYPES: [&str; 5] = ["bar", "bar", "line", "circle", "ring"];
pub(super) fn frames(
    book: &Book,
    s: u32,
    objects: &mut Vec<(String, String)>,
) -> Res<std::collections::BTreeMap<Pos, String>> {
    let mut out = std::collections::BTreeMap::new();
    let Some(settings) = book.settings(s) else {
        return Ok(out);
    };
    for g in &settings.charts {
        if !g.valid() {
            return Err("ODS · chart".into());
        }
        let range = |c| {
            esc(&ranges::address(
                book,
                s,
                Block {
                    top: g.start,
                    bottom: g.end,
                    left: c,
                    right: c,
                },
            ))
        };
        let (x, y) = (range(g.category), range(g.values));
        let kind = TYPES[g.kind];
        let series = if kind == "ring" { "circle" } else { kind };
        let id = objects.len() + 1;
        let path = format!("Chart{id}");
        let label = if g.labels { "value" } else { "none" };
        let style = format!(
            r#"<style:style style:name="plot" style:family="chart"><style:chart-properties chart:auto-size="true" chart:auto-position="true" chart:vertical="{}" chart:data-label-number="{label}"/></style:style><style:style style:name="series" style:family="chart"><style:chart-properties chart:data-label-number="{label}"/><style:graphic-properties draw:fill="solid" draw:fill-color="{}"/></style:style>"#,
            g.kind == 1,
            crate::charts::COLORS[g.palette][0]
        );
        let chart = format!(
            r#"<chart:chart chart:class="chart:{kind}" svg:width="405pt" svg:height="208.5pt" xlink:type="simple" xlink:href=".."><chart:title><text:p>{}</text:p></chart:title><chart:plot-area chart:style-name="plot" svg:x="15pt" svg:y="35pt" svg:width="375pt" svg:height="155pt"><chart:axis chart:dimension="x"><chart:categories table:cell-range-address="{x}"/></chart:axis><chart:axis chart:dimension="y"/><chart:series chart:style-name="series" chart:values-cell-range-address="{y}" chart:class="chart:{series}"/></chart:plot-area></chart:chart>"#,
            esc(&g.title)
        );
        objects.push((
            format!("{path}/content.xml"),
            content("chart", &style, &chart),
        ));
        let frame = format!(
            r##"<draw:frame draw:name="{path}" svg:width="405pt" svg:height="208.5pt" svg:x="4pt" svg:y="4pt"><draw:object draw:notify-on-update-of-ranges="{x} {y}" xlink:href="./{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame>"##
        );
        out.entry(g.anchor)
            .or_insert_with(String::new)
            .push_str(&frame);
    }
    Ok(out)
}
pub(super) fn read_chart(book: &Book, s: u32, anchor: Pos, xml: &str) -> Option<Chart> {
    let doc = Document::parse(xml).ok()?;
    let root = doc
        .descendants()
        .find(|n| n.has_tag_name("chart") && !attr(*n, "class").is_empty())?;
    let prop = |key: &str, val: &str| {
        doc.descendants()
            .any(|n| n.has_tag_name("chart-properties") && attr(n, key) == val)
    };
    let class = attr(root, "class").split(':').next_back()?;
    let mut kind = TYPES.iter().position(|v| *v == class)?;
    if kind == 0 && prop("vertical", "true") {
        kind = 1;
    }
    let title = root
        .children()
        .find(|n| n.has_tag_name("title"))
        .map(|n| {
            n.descendants()
                .filter(Node::is_text)
                .filter_map(|n| n.text())
                .collect()
        })
        .unwrap_or_default();
    let mut series = root.descendants().filter(|n| n.has_tag_name("series"));
    let (sheet, y) = ranges::range(book, s, attr(series.next()?, "values-cell-range-address"))?;
    if series.next().is_some() || sheet != s || y.left != y.right {
        return None;
    }
    let cat = root.descendants().find(|n| n.has_tag_name("categories"))?;
    let (sheet, x) = ranges::range(book, s, attr(cat, "cell-range-address"))?;
    if sheet != s || x.left != x.right || x.top != y.top || x.bottom != y.bottom {
        return None;
    }
    let palette = crate::charts::COLORS
        .iter()
        .position(|colors| {
            doc.descendants()
                .any(|n| attr(n, "fill-color").eq_ignore_ascii_case(colors[0]))
        })
        .unwrap_or(0);
    let g = Chart {
        kind,
        title,
        category: x.left,
        values: y.left,
        start: y.top,
        end: y.bottom,
        anchor,
        pivot: None,
        depth: false,
        projection: Default::default(),
        palette,
        finish: 0,
        labels: prop("data-label-number", "value") || prop("data-label-number", "percentage"),
    };
    g.valid().then_some(g)
}
#[test]
fn editable_charts() {
    let mut b = orders().unwrap();
    for kind in 0..5 {
        b.settings_mut(0).charts.push(Chart {
            kind,
            title: format!("Orders & {kind}"),
            category: 1,
            values: 6,
            start: 2,
            end: 9,
            anchor: (10 + kind as i32 * 16, 2),
            pivot: None,
            depth: false,
            projection: Default::default(),
            palette: 1,
            finish: 0,
            labels: true,
        });
    }
    let bytes = encode(&b).unwrap();
    if let Some(d) = std::env::var_os("HELION_INTEROP") {
        std::fs::write(std::path::Path::new(&d).join("graphs.ods"), &bytes).unwrap();
    }
    let mut copy = read(&bytes, &|_| Ok(())).unwrap();
    assert_eq!(
        copy.settings(0).unwrap().charts,
        b.settings(0).unwrap().charts
    );
    copy.set_user_input(0, 2, 4, "4").unwrap();
    assert_eq!(
        copy.settings(0).unwrap().charts[0].points(&copy, 0, false)[0].1,
        Some(128.)
    );
}
