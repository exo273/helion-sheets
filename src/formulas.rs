use super::*;
use ironcalc::base::{Function, expressions::types::CellReferenceRC, language::get_language};

fn catalog() -> Vec<(String, String)> {
    let es = get_language("es").unwrap();
    let en = get_language("en").unwrap();
    let mut rows = Function::into_iter()
        .map(|f| (f.to_localized_name(es), f.to_localized_name(en)))
        .collect::<Vec<_>>();
    rows.sort();
    rows
}
pub fn translate(m: &Book, s: u32, pos: Pos, formula: &str) -> String {
    let context = CellReferenceRC {
        sheet: m.get_model().workbook.worksheets[s as usize].name.clone(),
        row: pos.0,
        column: pos.1,
    };
    m.get_model().internal_formula_to_display(formula, &context)
}
pub fn browser(u: &Rc<Ui>, d: &gtk::Window, area: &Row) {
    let search = Entry::builder()
        .placeholder_text("Buscar en español o inglés, o pegar =SUM(A1:A5)")
        .margin_start(14)
        .margin_end(14)
        .margin_bottom(8)
        .max_length(8192)
        .build();
    area.append(&search);
    let rows = Row::new(Vertical, 2);
    let view = gtk::ScrolledWindow::builder()
        .min_content_height(270)
        .min_content_width(460)
        .child(&rows)
        .build();
    area.append(&view);
    let data = catalog();
    let ui = Rc::downgrade(u);
    let window = d.downgrade();
    let results = rows.clone();
    let update = move |entry: &Entry| {
        let Some(u) = ui.upgrade() else { return };
        while let Some(w) = rows.first_child() {
            rows.remove(&w)
        }
        let query = entry.text();
        let q = query.trim();
        let make = |primary: &str, secondary: &str, formula: String| {
            let b = Button::new();
            b.add_css_class("flat");
            let line = Row::new(Horizontal, 12);
            let left = label(primary);
            left.set_hexpand(true);
            left.set_xalign(0.);
            left.set_max_width_chars(30);
            let right = label(secondary);
            right.add_css_class("dim-label");
            line.append(&left);
            line.append(&right);
            b.set_child(Some(&line));
            b.set_tooltip_text(Some(&formula));
            let dialog = window.clone();
            bind(&b, &u, move |u| {
                if let Some(d) = dialog.upgrade() {
                    d.close()
                }
                u.edit(Some(&formula))
            });
            rows.append(&b)
        };
        if q.starts_with('=') {
            let local = translate(&u.book.borrow(), u.sheet.get(), u.anchor.get(), q);
            make(
                &local,
                if local == q {
                    "Insertar sin cambios"
                } else {
                    "Insertar traducción"
                },
                local.clone(),
            );
        } else {
            let key = q.to_uppercase();
            for (local, english) in &data {
                if local.contains(&key) || english.contains(&key) {
                    make(local, english, format!("={local}("))
                }
            }
            if rows.first_child().is_none() {
                rows.append(&label("Sin coincidencias en el catálogo local"))
            }
        }
        view.vadjustment().set_value(0.);
    };
    update(&search);
    search.connect_changed(update);
    search.connect_activate(move |_| {
        if let Some(b) = results.first_child().and_downcast::<Button>() {
            b.emit_clicked()
        }
    });
    d.set_default_widget(None::<&Button>);
    search.grab_focus();
}

#[test]
fn bilingual_names() {
    let entries = catalog();
    let es = get_language("es").unwrap();
    for (local, en) in entries {
        let f = es.functions.lookup(&local).unwrap();
        assert_eq!(
            f.to_localized_name(get_language("en").unwrap()),
            en,
            "{local}"
        );
    }
    let book = empty();
    assert_eq!(
        translate(&book, 0, (1, 1), r#"=IF(A2>1.5,SUM(B2:D2),"SUM, IF")"#),
        r#"=SI(A2>1,5;SUMA(B2:D2);"SUM, IF")"#
    );
}

#[test]
fn excel_edge_cases() {
    let mut m = empty();
    for (i, (formula, want)) in [
        ("=YEAR(1)", 1900.),
        ("=DAY(60)", 29.),
        ("=MONTH(0)", 1.),
        ("=SUMXMY2(2,4)", 4.),
        ("=VAR(TRUE,FALSE,TRUE)", 1. / 3.),
        ("=SUMSQ(TRUE,TRUE,FALSE)", 2.),
        ("=AVEDEV(TRUE,FALSE)", 0.5),
        ("=DEVSQ(\"1\",\"2\",2)", 2. / 3.),
    ]
    .into_iter()
    .enumerate()
    {
        let row = i as i32 + 1;
        let local = translate(&m, 0, (row, 1), formula);
        m.set_user_input(0, row, 1, &local).unwrap();
        let CellValue::Number(v) = m.get_model().get_cell_value_by_index(0, row, 1).unwrap() else {
            panic!("{local}")
        };
        assert!((v - want).abs() < 1e-9, "{local} {v}");
    }
    for (r, c, t) in [(1, 2, "A"), (2, 2, "B"), (2, 3, "4"), (2, 4, "5")] {
        m.set_user_input(0, r, c, t).unwrap();
    }
    m.set_user_input(0, 1, 6, r#"=BUSCARX("B";B1:B2;C1:D2)"#)
        .unwrap();
    assert_eq!(value(&m, 0, 1, 6), "4");
    assert_eq!(value(&m, 0, 1, 7), "5");
    m.set_user_input(0, 2, 6, r#"=BUSCARV("B";B:D;3;FALSO)"#)
        .unwrap();
    assert_eq!(value(&m, 0, 2, 6), "5");
}

#[test]
fn forecast_ets_catalog_limit() {
    // Update COMPATIBILITY.md when the engine starts evaluating these names.
    let mut m = empty();
    for row in 1..=4 {
        m.set_user_input(0, row, 1, &row.to_string()).unwrap();
        m.set_user_input(0, row, 2, &(row * 10).to_string())
            .unwrap();
    }
    let unsupported = &get_language("es").unwrap().errors.nimpl;
    for (row, input) in [
        "=FORECAST.ETS(5,B1:B4,A1:A4)",
        "=FORECAST.ETS.CONFINT(5,B1:B4,A1:A4)",
        "=FORECAST.ETS.SEASONALITY(B1:B4,A1:A4)",
        "=FORECAST.ETS.STAT(B1:B4,A1:A4,1)",
    ]
    .iter()
    .enumerate()
    {
        let row = row as i32 + 1;
        let formula = translate(&m, 0, (row, 3), input);
        assert!(formula.starts_with("=PRONOSTICO.ETS"), "{formula}");
        m.set_user_input(0, row, 3, &formula).unwrap();
        assert_eq!(&value(&m, 0, row, 3), unsupported, "{formula}");
    }
}
