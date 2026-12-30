use super::*;

// Keep the display mask separate from the full precision of office:time-value.
pub(super) fn read(n: Node) -> Option<String> {
    if n.has_tag_name("number-style") || n.has_tag_name("percentage-style") {
        let mut parts = n.children().filter(Node::is_element);
        let data = parts.next()?;
        let percent = n.has_tag_name("percentage-style");
        if percent
            && !parts
                .next()
                .is_some_and(|p| p.has_tag_name("text") && p.text() == Some("%"))
        {
            return None;
        }
        if parts.next().is_some() {
            return None;
        }
        if data.has_tag_name("fraction")
            && attr(data, "min-numerator-digits") == "1"
            && attr(data, "min-denominator-digits") == "1"
            && attr(data, "denominator-value").is_empty()
        {
            return Some("# ?/?".into());
        }
        let places = attr(data, "decimal-places")
            .parse::<usize>()
            .ok()
            .filter(|n| *n <= 12)?;
        if attr(data, "min-decimal-places")
            .parse::<usize>()
            .is_ok_and(|v| v != places)
        {
            return None;
        }
        let mut mask = String::from(
            match (attr(data, "grouping"), attr(data, "min-integer-digits")) {
                ("true", "0") => "#,###",
                ("true", _) => "#,##0",
                (_, "0") => "#",
                _ => "0",
            },
        );
        if places > 0 {
            mask.push('.');
            mask += &"0".repeat(places);
        }
        if data.has_tag_name("scientific-number") {
            let digits = attr(data, "min-exponent-digits")
                .parse::<usize>()
                .ok()
                .filter(|v| (1..=6).contains(v))?;
            mask += "E+";
            mask += &"0".repeat(digits);
        } else if !data.has_tag_name("number") {
            return None;
        }
        if percent {
            mask.push('%');
        }
        return Some(mask);
    }
    let mut fmt = String::new();
    for p in n.children().filter(Node::is_element) {
        let long = attr(p, "style") == "long";
        match p.tag_name().name() {
            "month" if attr(p, "textual") == "true" && !long => fmt += "mmm",
            "month" if !long => fmt += "m",
            "year" if !long => fmt += "yy",
            "day" if !long => fmt += "d",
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
    let special = match fmt {
        "mmm, yy" => Some(
            r#"<number:month number:textual="true"/><number:text>, </number:text><number:year/>"#,
        ),
        "m/d/yy" => Some(
            "<number:month/><number:text>/</number:text><number:day/><number:text>/</number:text><number:year/>",
        ),
        "mm-dd" => Some(
            r#"<number:month number:style="long"/><number:text>-</number:text><number:day number:style="long"/>"#,
        ),
        _ => None,
    };
    if let Some(body) = special {
        return Some(format!(
            r#"<number:date-style style:name="MASK">{body}</number:date-style>"#
        ));
    }
    if fmt == "hh:mm" {
        return Some(format!(
            r#"<number:time-style style:name="MASK">{}<number:text>:</number:text>{}</number:time-style>"#,
            field("hours"),
            field("minutes")
        ));
    }
    if fmt == "# ?/?" {
        return Some(r#"<number:number-style style:name="MASK"><number:fraction number:min-integer-digits="0" number:min-numerator-digits="1" number:min-denominator-digits="1"/></number:number-style>"#.into());
    }
    let plain = fmt.strip_suffix('%').unwrap_or(fmt);
    let (mantissa, exp) = plain.split_once("E+").unwrap_or((plain, ""));
    let (whole, decimal) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if matches!(whole, "0" | "#" | "#,##0" | "#,###")
        && decimal.len() <= 12
        && exp.len() <= 6
        && decimal.bytes().chain(exp.bytes()).all(|b| b == b'0')
    {
        let (style, end) = if plain != fmt {
            ("percentage", "<number:text>%</number:text>")
        } else {
            ("number", "")
        };
        let (tag, extra) = if exp.is_empty() {
            ("number", String::new())
        } else {
            (
                "scientific-number",
                format!(r#" number:min-exponent-digits="{}""#, exp.len()),
            )
        };
        return Some(format!(
            r#"<number:{style}-style style:name="MASK"><number:{tag} number:decimal-places="{}" number:min-integer-digits="{}" number:grouping="{}"{extra}/>{end}</number:{style}-style>"#,
            decimal.len(),
            u8::from(whole.ends_with('0')),
            whole.contains(',')
        ));
    }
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

#[test]
fn number_masks_roundtrip() {
    for mask in [
        "0.00",
        "#,###",
        "0%",
        "0.00E+000",
        "# ?/?",
        "mmm, yy",
        "m/d/yy",
        "mm-dd",
        "hh:mm",
    ] {
        let xml = content("spreadsheet", &write(mask).unwrap(), "");
        let doc = Document::parse(&xml).unwrap();
        let node = doc
            .descendants()
            .find(|n| attr(*n, "name") == "MASK")
            .unwrap();
        assert_eq!(read(node).as_deref(), Some(mask));
    }
}
