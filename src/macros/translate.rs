//! Translate statements into a line-numbered reading guide. Expressions stay verbatim.
use super::*;
use regex::Regex;
use std::{fmt::Write, sync::LazyLock};

static CELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?ix)^((?:(?:[a-z_]\w*)\s*\.\s*)?(?:(?:WorkSheets|Sheets)\s*\(\s*(?:"(?:[^"]|"")*"|\d+)\s*\)\s*\.\s*)?)"#,
        r#"(?:Range\s*\(\s*"([^"]+)"\s*\)|Cells\s*\(\s*(\d+)\s*,\s*(\d+)\s*\))"#,
        r#"\s*(?:\.\s*([a-z.0-9]+))?\s*(?:=\s*(.+))?$"#
    ))
    .unwrap()
});
static ROUTINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:public|private|friend|static)\s+)*(sub|function)\s+(.+)$").unwrap()
});

fn cell_op(s: &str) -> Option<String> {
    let caps = CELL.captures(s)?;
    let mut target = String::new();
    if let Some(sheet) = caps.get(1)
        && !sheet.as_str().is_empty()
    {
        write!(target, "{} → ", sheet.as_str().trim().trim_end_matches('.')).ok()?
    }
    if let Some(range) = caps.get(2) {
        let clean = range.as_str().replace('$', "");
        let parts = clean.split(':').collect::<Vec<_>>();
        if parts.len() > 2 || parts.iter().any(|v| parse(v).is_none()) {
            return None;
        }
        target.push_str(range.as_str());
    } else {
        let (r, c) = (caps[3].parse().ok()?, caps[4].parse().ok()?);
        if !(1..=ROWS).contains(&r) || !(1..=COLS).contains(&c) {
            return None;
        }
        target.push_str(&addr(r, c))
    }
    let property = caps.get(5).map_or("", |m| m.as_str()).to_ascii_lowercase();
    if let Some(expr) = caps.get(6) {
        let what = match property.as_str() {
            "" | "value" | "value2" => "Valor",
            "formula" | "formulalocal" => "Fórmula",
            "formular1c1" => "Fórmula F1C1",
            "font.bold" => "Negrita",
            "font.italic" => "Cursiva",
            "font.color" => "Color del texto",
            "interior.color" => "Relleno",
            "numberformat" | "numberformatlocal" => "Formato numérico",
            _ => return None,
        };
        Some(format!("{what} en {target} ← {}", expr.as_str()))
    } else {
        let op = match property.as_str() {
            "clearcontents" => "Borrar contenido de",
            "clear" => "Borrar contenido y formato de",
            "clearformats" => "Borrar formato de",
            "select" | "activate" => "Seleccionar",
            "copy" => "Copiar",
            _ => return None,
        };
        Some(format!("{op} {target}"))
    }
}

#[derive(Default)]
pub struct Guide {
    pub text: String,
    pub unknown: usize,
    pub count: usize,
}
impl Guide {
    fn statement(&mut self, n: usize, line: &str) {
        let s = line.trim();
        let lower = s.to_ascii_lowercase();
        if s.is_empty()
            || lower.starts_with("attribute ")
            || lower == "rem"
            || lower.starts_with("rem ")
        {
            return;
        }
        self.count += 1;
        let explanation = if let Some(m) = ROUTINE.captures(s) {
            format!(
                "{}  {}",
                if m[1].eq_ignore_ascii_case("sub") {
                    "Procedimiento"
                } else {
                    "Función"
                },
                &m[2]
            )
        } else if let Some(op) = cell_op(s) {
            op
        } else if matches!(
            lower.as_str(),
            "end sub" | "end function" | "end if" | "end with" | "next" | "loop" | "wend"
        ) {
            format!("Fin de bloque  ·  {s}")
        } else if lower == "else" {
            "En caso contrario".into()
        } else if lower == "option explicit" {
            "Exigir variables declaradas".into()
        } else if let Some((prefix, desc)) = [
            ("for each ", "Recorrer"),
            ("for ", "Repetir"),
            ("next ", "Siguiente"),
            ("do while ", "Repetir mientras"),
            ("while ", "Mientras"),
            ("if ", "Condición"),
            ("elseif ", "Otra condición"),
            ("with ", "Usar objeto"),
            ("dim ", "Declarar"),
            ("const ", "Constante"),
            ("set ", "Asignar objeto"),
            ("msgbox ", "Mostrar mensaje"),
            ("wscript.echo ", "Mostrar texto"),
            ("call ", "Llamar a"),
        ]
        .iter()
        .find(|(p, _)| lower.starts_with(p))
        {
            format!("{desc}  ·  {}", s[prefix.len()..].trim())
        } else {
            self.unknown += 1;
            format!("Sin traducir  ·  {s}")
        };
        writeln!(self.text, "{n:>4}   {explanation}").unwrap();
    }
}

pub fn guide(source: &str) -> Guide {
    let mut g = Guide::default();
    let mut pending = String::new();
    let mut start = 1;
    for (i, line) in source.lines().enumerate() {
        if pending.is_empty() {
            start = i + 1
        }
        let mut quoted = false;
        let mut begin = 0;
        let mut end = line.len();
        for (idx, ch) in line.char_indices() {
            match ch {
                '"' => quoted = !quoted,
                '\'' if !quoted => {
                    end = idx;
                    break;
                }
                ':' if !quoted && !line[idx..].starts_with(":=") => {
                    pending.push_str(&line[begin..idx]);
                    g.statement(start, &pending);
                    pending.clear();
                    start = i + 1;
                    begin = idx + 1;
                }
                _ => (),
            }
        }
        let rest = line[begin..end].trim_end();
        if !quoted && let Some(part) = rest.strip_suffix(" _") {
            pending.push_str(part);
            pending.push(' ');
        } else {
            pending.push_str(rest);
            g.statement(start, &pending);
            pending.clear()
        }
    }
    if !pending.is_empty() {
        g.statement(start, &format!("_ {pending}"))
    }
    if g.text.is_empty() {
        g.text = "Sin instrucciones visibles en este módulo.".into()
    }
    g
}

#[test]
fn translates_mixed_source() {
    let g = guide(
        r#"Private Sub Libro()
    Worksheets("Resumen").Cells(3, 27).Value2 = _
      "L'été: ""sol""" ' comentario
    Range("$A$2:B3").ClearContents : Range("C2").Formula = "=SUM(A1:A3)"
    UnknownThing
End Sub"#,
    );
    assert!(g.text.contains("AA3 ← \"L'été: \"\"sol\"\"\""));
    assert!(g.text.contains("Borrar contenido de $A$2:B3"));
    assert!(g.text.contains("Fórmula en C2"));
    assert_eq!((g.count, g.unknown), (6, 1));
}
#[test]
fn unrecognized_is_explicit() {
    let g = guide(
        "REM ignored\nCells(0,2) = 1\nRange(\"XFE1\").Select\nWScript.Echo \"hola\"\nCells(i,j).Delete",
    );
    assert_eq!((g.count, g.unknown), (4, 3));
}

#[test]
fn script_object_qualifiers() {
    let g = guide("hoja.Cells(2, 3).Value = 4\nThisWorkbook.Sheets(1).Range(\"B5\").Select");
    assert_eq!(g.unknown, 0);
    assert!(g.text.contains("hoja → C2"));
    assert!(g.text.contains("ThisWorkbook.Sheets(1) → B5"));
}
