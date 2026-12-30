use super::*;

// Keep the display mask separate from the full precision of office:time-value.
pub(super) fn read(n: Node) -> Option<String> {
    let mut fmt = String::new();
    for p in n.children().filter(Node::is_element) {
        let long = attr(p, "style") == "long";
        match p.tag_name().name() {
            "day" if long => fmt += "dd",
            "month" if long && attr(p, "textual") != "true" => fmt += "mm",
            "year" if long => fmt += "yyyy",
            "hours" if long => fmt += "hh",
            "minutes" if long => fmt += "mm",
            "seconds" if long => {
                fmt += "ss";
                if let Ok(d @ 1..=6) = attr(p, "decimal-places").parse::<usize>() {
                    fmt.push('.');
                    fmt += &"0".repeat(d);
                }
            }
            "am-pm" => fmt += "AM/PM",
            "text" => fmt += p.text()?,
            _ => return None,
        }
        if fmt.len() > 40 {
            return None;
        }
    }
    write(&fmt).map(|_| fmt)
}
pub(super) fn write(fmt: &str) -> Option<String> {
    let field = |k: &str| format!(r#"<number:{k} number:style="long"/>"#);
    let colon = "<number:text>:</number:text>";
    if let Some(z) = fmt.strip_prefix("hh:mm:ss.") {
        if !(1..=6).contains(&z.len()) || !z.bytes().all(|b| b == b'0') {
            return None;
        }
        return Some(format!(
            r#"<number:time-style style:name="MASK">{}{colon}{}{colon}<number:seconds number:style="long" number:decimal-places="{}"/></number:time-style>"#,
            field("hours"),
            field("minutes"),
            z.len()
        ));
    }
    let (date, clock) = fmt.split_once(' ').unwrap_or((fmt, ""));
    let order = match date {
        "mm/dd/yyyy" => ["month", "day", "year"],
        "dd/mm/yyyy" => ["day", "month", "year"],
        _ => return None,
    };
    let mut body = order.map(field).join("<number:text>/</number:text>");
    if !clock.is_empty() {
        if clock != "hh:mm AM/PM" {
            return None;
        }
        body += &format!(
            "<number:text> </number:text>{}{colon}{}<number:text> </number:text><number:am-pm/>",
            field("hours"),
            field("minutes")
        );
    }
    Some(format!(
        r#"<number:date-style style:name="MASK">{body}</number:date-style>"#
    ))
}
#[test]
fn display_masks() {
    for fmt in ["mm/dd/yyyy", "dd/mm/yyyy hh:mm AM/PM", "hh:mm:ss.00"] {
        let s = write(fmt)
            .unwrap()
            .replace("number:", "")
            .replace("style:", "");
        let d = Document::parse(&s).unwrap();
        assert_eq!(read(d.root_element()).as_deref(), Some(fmt));
    }
}
