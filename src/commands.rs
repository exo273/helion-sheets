use super::*;
use gtk::gdk::{Key as K, ModifierType as M};
const SHORTCUTS: &[(&str, &str)] = &[
    ("Atajos de teclado", "F1"),
    ("Editar celda", "F2"),
    ("Ir a", "Ctrl+G / F5"),
    ("Barra de fórmulas", "F6"),
    ("Menú contextual", "Shift+F10"),
    ("Cambiar de hoja", "Ctrl+PgUp / PgDn"),
    ("Nueva hoja", "Shift+F11"),
    ("Saltar al borde de los datos", "Ctrl+↔ / ↕"),
    ("Seleccionar fila", "Shift+Space"),
    ("Seleccionar columna", "Ctrl+Space"),
    ("Seleccionar todo", "Ctrl+A"),
    ("Copiar", "Ctrl+C"),
    ("Cortar", "Ctrl+X"),
    ("Pegar", "Ctrl+V"),
    ("Deshacer", "Ctrl+Z"),
    ("Rehacer", "Ctrl+Y"),
    ("Rellenar abajo", "Ctrl+D"),
    ("Rellenar derecha", "Ctrl+R"),
    ("Autosuma", "Alt+="),
    ("Filtro", "Ctrl+Shift+L"),
    ("Lista", "Alt+↓"),
    ("Recalcular", "F9"),
    ("Formato", "Ctrl+1"),
    ("Negrita", "Ctrl+B"),
    ("Cursiva", "Ctrl+I"),
    ("Subrayado", "Ctrl+U"),
    ("Buscar", "Ctrl+F"),
    ("Nuevo", "Ctrl+N"),
    ("Abrir", "Ctrl+O"),
    ("Guardar", "Ctrl+S"),
    ("Guardar como", "F12 / Ctrl+Shift+S"),
    ("Imprimir", "Ctrl+P"),
];
pub fn hint(name: &str) -> Option<&'static str> {
    SHORTCUTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, keys)| *keys)
}
pub fn describe(m: &Book, a: &Area, pos: Pos) -> String {
    let (r, c) = pos;
    let v = value(m, a.sheet, r, c);
    let sheet = &m.get_model().workbook.worksheets[a.sheet as usize].name;
    let text = if v.is_empty() {
        tr("Vacía").to_owned()
    } else {
        v.chars().take(180).collect()
    };
    let mut line = format!("{sheet}, {} {}, {text}", tr("Celda"), addr(r, c));
    if a.height > 1 || a.width > 1 {
        line += &format!(
            ", {}, {} {}, {} {}",
            styles::range(a),
            a.height,
            tr("Filas"),
            a.width,
            tr("Columnas")
        )
    }
    if m.settings(a.sheet)
        .and_then(|d| d.filter.as_ref())
        .is_some_and(|f| r == f.block.top && f.block.contains(r, c))
    {
        line += &format!(", {}, Alt+↓", tr("Filtro"));
    } else if matches!(m.rule(a.sheet, r, c), Some(records::Rule::List(_))) {
        line += &format!(", {}, Alt+↓", tr("Lista"))
    }
    line
}
fn edge(m: &Book, s: u32, (r, c): Pos, vertical: bool, dir: i32) -> Pos {
    use ironcalc::base::types::Cell::EmptyCell;
    let ws = &m.get_model().workbook.worksheets[s as usize];
    let (start, max) = if vertical { (r, ROWS) } else { (c, COLS) };
    let point = |n| if vertical { (n, c) } else { (r, n) };
    let boundary = if dir == 1 { max } else { 1 };
    let visible = |n| !vertical || !m.hidden.contains(&n);
    let filled = |n| {
        let (y, x) = point(n);
        ws.cell(y, x)
            .is_some_and(|v| !matches!(v.as_ref(), EmptyCell { .. }))
    };
    let mut range = (1..=(boundary - start).abs())
        .map(|i| start + i * dir)
        .filter(|&n| visible(n));
    let Some(next) = range.next() else {
        return (r, c);
    };
    if filled(next) {
        if !filled(start) {
            return point(next);
        }
        return point(range.take_while(|&n| filled(n)).last().unwrap_or(next));
    }
    // Search sparse cells instead of testing up to a million empty rows.
    let nearest = ws
        .sheet_data
        .cells()
        .filter_map(|(y, x, v)| {
            let n = if vertical { y } else { x };
            (point(n) == (y, x)
                && (n - start) * dir > 0
                && visible(n)
                && !matches!(v.as_ref(), EmptyCell { .. }))
            .then_some(n)
        })
        .min_by_key(|n| (start - n).abs());
    point(nearest.unwrap_or_else(|| {
        (0..=(boundary - start).abs())
            .map(|i| boundary - i * dir)
            .find(|&n| visible(n))
            .unwrap_or(start)
    }))
}
impl Ui {
    pub fn help_keys(&self) {
        let (w, body) = tools::dialog(self, "Atajos de teclado");
        let list = Row::new(Vertical, 6);
        for &(action, keys) in SHORTCUTS {
            let line = Row::new(Horizontal, 18);
            let l = Label::new(Some(tr(action)));
            l.set_hexpand(true);
            l.set_xalign(0.);
            line.append(&l);
            let k = Label::new(Some(keys));
            k.add_css_class("dim-label");
            line.append(&k);
            list.append(&line);
        }
        body.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .propagate_natural_width(true)
                .min_content_height(420)
                .build(),
        );
        w.present()
    }
}
