use super::*;

#[derive(Clone, Default)]
pub(crate) struct Page {
    lengths: Vec<(&'static str, String)>,
    landscape: bool,
    hide_header: bool,
    hide_footer: bool,
}

#[derive(Default)]
pub(super) struct Pages {
    masters: HashMap<String, Page>,
    tables: HashMap<String, String>,
}

fn length(raw: &str) -> bool {
    ["cm", "mm", "in", "pt", "pc"].iter().any(|u| {
        raw.strip_suffix(u).is_some_and(|n| {
            n.len() <= 24
                && n.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                && n.parse::<f64>().is_ok_and(|f| f <= 10000.)
        })
    })
}
impl Pages {
    pub(super) fn collect(&mut self, doc: &Document) {
        let layouts: HashMap<_, _> = doc
            .descendants()
            .filter(|n| n.has_tag_name("page-layout"))
            .filter_map(|n| {
                let prop = n
                    .children()
                    .find(|c| c.has_tag_name("page-layout-properties"))?;
                let lengths = [
                    "margin",
                    "margin-left",
                    "margin-right",
                    "margin-top",
                    "margin-bottom",
                    "page-width",
                    "page-height",
                ]
                .into_iter()
                .filter_map(|key| {
                    let v = attr(prop, key);
                    length(v).then(|| (key, v.to_owned()))
                })
                .collect();
                Some((
                    attr(n, "name"),
                    Page {
                        lengths,
                        landscape: attr(prop, "print-orientation") == "landscape",
                        ..Default::default()
                    },
                ))
            })
            .collect();
        for n in doc.descendants().filter(Node::is_element) {
            if n.has_tag_name("master-page") {
                let mut page = layouts
                    .get(attr(n, "page-layout-name"))
                    .cloned()
                    .unwrap_or_default();
                let hidden = |kind: &str| {
                    n.children()
                        .any(|v| v.has_tag_name(kind) && attr(v, "display") == "false")
                };
                page.hide_header = hidden("header");
                page.hide_footer = hidden("footer");
                if page.hide_header
                    || page.hide_footer
                    || page.landscape
                    || !page.lengths.is_empty()
                {
                    self.masters.insert(attr(n, "name").into(), page);
                }
            } else if n.has_tag_name("style") && attr(n, "family") == "table" {
                self.tables
                    .insert(attr(n, "name").into(), attr(n, "master-page-name").into());
            }
        }
    }
    pub(super) fn page(&self, n: Node) -> Option<Page> {
        self.masters
            .get(self.tables.get(attr(n, "style-name"))?)
            .cloned()
    }
}
#[derive(Default)]
pub(super) struct Output {
    layouts: String,
    masters: String,
}
impl Output {
    pub(super) fn table(&mut self, s: u32, page: Option<&Page>, styles: &mut String) -> String {
        let Some(page) = page else {
            return String::new();
        };
        let orientation = if page.landscape {
            "landscape"
        } else {
            "portrait"
        };
        self.layouts += &format!(
            r#"<style:page-layout style:name="Layout{s}"><style:page-layout-properties style:print-orientation="{orientation}""#
        );
        for (key, v) in &page.lengths {
            self.layouts += &format!(r#" fo:{key}="{v}""#);
        }
        self.layouts += "/></style:page-layout>";
        self.masters += &format!(
            r#"<style:master-page style:name="Print{s}" style:page-layout-name="Layout{s}">"#
        );
        for (tag, hidden, field) in [
            ("header", page.hide_header, "sheet-name"),
            ("footer", page.hide_footer, "page-number"),
        ] {
            self.masters += &if hidden {
                format!(r#"<style:{tag} style:display="false"/>"#)
            } else {
                format!("<style:{tag}><text:p><text:{field}/></text:p></style:{tag}>")
            };
        }
        self.masters += "</style:master-page>";
        *styles += &format!(
            r#"<style:style style:name="Sheet{s}" style:family="table" style:master-page-name="Print{s}"/>"#
        );
        format!(r#" table:style-name="Sheet{s}""#)
    }
    pub(super) fn xml(self) -> String {
        if self.masters.is_empty() {
            return String::new();
        }
        format!(
            "<office:automatic-styles>{}</office:automatic-styles><office:master-styles>{}</office:master-styles>",
            self.layouts, self.masters
        )
    }
}

#[test]
fn separate_print_styles() {
    let mut pages = Pages::default();
    let xml=Document::parse(r#"<doc><page-layout name="L"><page-layout-properties margin-top="1in" print-orientation="landscape"/></page-layout><master-page name="M" page-layout-name="L"><header display="false"/></master-page><style family="table" name="T" master-page-name="M"/><table style-name="T"/><table/></doc>"#).unwrap();
    pages.collect(&xml);
    let mut sheets = xml.descendants().filter(|n| n.has_tag_name("table"));
    let p = pages.page(sheets.next().unwrap()).unwrap();
    assert!(p.hide_header && !p.hide_footer && p.landscape);
    assert_eq!(p.lengths, [("margin-top", "1in".to_owned())]);
    assert!(pages.page(sheets.next().unwrap()).is_none());
    assert!(!length("1in invalid"));
}
