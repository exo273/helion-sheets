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
