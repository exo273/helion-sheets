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
