use super::*;
pub fn run(j: helion_core::cli::Job) -> helion_core::cli::Output {
    let m = match j.input.as_deref() {
        Some(p) => files::import(p, &|_| Ok(()))?,
        None => book::empty(),
    };
    let names = m
        .get_worksheets_properties()
        .into_iter()
        .map(|p| p.name.clone())
        .collect::<Vec<_>>();
    if j.action == "info" {
        return Ok(serde_json::json!({"sheets":names}).to_string().into_bytes());
    }
    let ext = j.extension();
    if j.action == "text" || matches!(ext.as_str(), "csv" | "tsv") {
        let i = j.index.unwrap_or(0);
        if i >= names.len() {
            return Err("Sheet not found".into());
        }
        let s = i as u32;
        let (r, c) = book::dim(&m, s);
        if i64::from(r) * i64::from(c) > book::LIMIT {
            return Err("Delimited output exceeds cell limit".into());
        }
        return book::delimited(
            &m,
            &book::area(s, 1, 1, r, c),
            if ext == "csv" { b';' } else { b'\t' },
        );
    }
    if j.visual() {
        return printing::headless(&m, names.len(), &j);
    }
    if j.index.is_some() {
        return Err("--index requires text, CSV or TSV".into());
    }
    match ext.as_str() {
        "xlsx" => book::encode_named(
            &m,
            j.output
                .as_ref()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap_or("Book.xlsx"),
        ),
        "ods" => ods::encode(&m),
        _ => Err("Expected XLSX, ODS, CSV or TSV".into()),
    }
}
