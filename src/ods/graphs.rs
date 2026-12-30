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

// Sheet-level charts can use a horizontal series or a different source sheet.
// Rebuild from typed references, never copy embedded XML or resolve external links.
#[derive(Clone)]
pub(crate) struct SheetChart {
    pub ranges: Vec<(u32, Block)>,
    rect: [f64; 4],
    legend: Option<String>,
    title: String,
    kind: &'static str,
}

impl SheetChart {
    pub(super) fn parse(book: &Book, sheet: u32, frame: Node, xml: &str) -> Option<Self> {
        let doc = Document::parse(xml).ok()?;
        let root = doc
            .descendants()
            .find(|n| n.has_tag_name("chart") && !attr(*n, "class").is_empty())?;
        let class = attr(root, "class").split(':').next_back()?;
        let kind = TYPES.into_iter().find(|v| *v == class)?;
        let mut series = root.descendants().filter(|n| n.has_tag_name("series"));
        let values = series.next()?;
        if series.next().is_some() {
            return None;
        }
        let categories = root.descendants().find(|n| n.has_tag_name("categories"))?;
        let mut ranges = Vec::new();
        for raw in [
            attr(categories, "cell-range-address"),
            attr(values, "values-cell-range-address"),
            attr(values, "label-cell-address"),
        ] {
            if raw.is_empty() && ranges.len() == 2 {
                break;
            }
            let (s, b) = ranges::range(book, sheet, raw)?;
            ranges.push((book.id(s), b));
        }
        let rect =
            ["x", "y", "width", "height"].map(|key| layout::points(attr(frame, key)).unwrap_or(0.));
        if rect[2] == 0. || rect[3] == 0. {
            return None;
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
        let legend = root
            .children()
            .find(|n| n.has_tag_name("legend"))
            .map(|n| attr(n, "legend-position"))
            .filter(|p| matches!(*p, "bottom" | "top" | "start" | "end"))
            .map(String::from);
        Some(Self {
            ranges,
            rect,
            title,
            kind,
            legend,
        })
    }
    pub(super) fn write(&self, book: &Book, objects: &mut Vec<(String, String)>) -> Option<String> {
        let refs = self
            .ranges
            .iter()
            .map(|(id, b)| {
                let s = book
                    .get_model()
                    .workbook
                    .worksheets
                    .iter()
                    .position(|w| w.sheet_id == *id)?;
                Some(esc(&ranges::address(book, s as u32, *b)))
            })
            .collect::<Option<Vec<_>>>()?;
        let [x, y, w, h] = self.rect;
        let kind = self.kind;
        let label = refs
            .get(2)
            .map(|r| format!(r#" chart:label-cell-address="{r}""#))
            .unwrap_or_default();
        let title = if self.title.is_empty() {
            String::new()
        } else {
            format!(
                "<chart:title><text:p>{}</text:p></chart:title>",
                esc(&self.title)
            )
        };
        let legend = self
            .legend
            .as_ref()
            .map(|pos| format!(r#"<chart:legend chart:legend-position="{pos}"/>"#))
            .unwrap_or_default();
        let values = self.ranges[1].1;
        let orientation = if values.left == values.right {
            "columns"
        } else {
            "rows"
        };
        let count = (values.right - values.left).max(values.bottom - values.top) + 1;
        let style = format!(
            r#"<style:style style:name="plot" style:family="chart"><style:chart-properties chart:series-source="{orientation}" chart:auto-size="true" chart:auto-position="true"/></style:style><style:style style:name="axis" style:family="chart"><style:chart-properties chart:display-label="true"/></style:style>"#
        );
        let data = refs.join(" ");
        let chart = format!(
            r#"<chart:chart chart:class="chart:{kind}" svg:width="{w}pt" svg:height="{h}pt" xlink:type="simple" xlink:href="..">{title}{legend}<chart:plot-area chart:style-name="plot" table:cell-range-address="{data}" chart:data-source-has-labels="both" svg:x="12pt" svg:y="20pt" svg:width="{}pt" svg:height="{}pt"><chart:axis chart:dimension="x" chart:style-name="axis" chart:name="primary-x"><chart:categories table:cell-range-address="{}"/></chart:axis><chart:axis chart:dimension="y" chart:style-name="axis" chart:name="primary-y"/><chart:series chart:class="chart:{kind}" chart:values-cell-range-address="{}"{label}><chart:data-point chart:repeated="{count}"/></chart:series></chart:plot-area></chart:chart>"#,
            (w - 24.).max(1.),
            (h - 40.).max(1.),
            refs[0],
            refs[1]
        );
        let path = format!("Chart{}", objects.len() + 1);
        objects.push((
            format!("{path}/content.xml"),
            content("chart", &style, &chart),
        ));
        Some(format!(
            r#"<draw:frame draw:name="{path}" svg:x="{x}pt" svg:y="{y}pt" svg:width="{w}pt" svg:height="{h}pt"><draw:object draw:notify-on-update-of-ranges="{}" xlink:href="./{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame>"#,
            refs.join(" ")
        ))
    }
}

#[test]
fn sheet_chart_links_follow_edits() {
    let mut b = orders().unwrap();
    let sheet = b.id(0);
    let range = |c| {
        (
            sheet,
            Block {
                top: 2,
                bottom: 9,
                left: c,
                right: c,
            },
        )
    };
    b.settings_mut(0).odf_charts.push(SheetChart {
        ranges: vec![range(1), range(6)],
        rect: [4., 4., 300., 200.],
        kind: "bar",
        title: "Sales & costs".into(),
        legend: Some("bottom".into()),
    });
    let mut copy = read(&encode(&b).unwrap(), &|_| Ok(())).unwrap();
    copy.restructure(&area(0, 3, 1, 1, 1), true, true).unwrap();
    let copy = read(&encode(&copy).unwrap(), &|_| Ok(())).unwrap();
    let chart = &copy.settings(0).unwrap().odf_charts[0];
    assert_eq!(chart.ranges[1].1.bottom, 10);
    assert_eq!(chart.title, "Sales & costs");
    assert_eq!(chart.legend.as_deref(), Some("bottom"));
}
