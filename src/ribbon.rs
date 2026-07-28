use super::*;
const TABS: &[(&str, &[&str])] = &[
    (
        "Inicio",
        &[
            "Pegar",
            "Copiar",
            "Cortar",
            "|",
            "Tamaño",
            "Negrita",
            "Cursiva",
            "Subrayado",
            "Color de texto",
            "Relleno",
            "|",
            "Izquierda",
            "Centrar",
            "Derecha",
            "Combinar",
            "|",
            "Número",
            "%",
            "Moneda",
            "|",
            "Autosuma",
            "Funciones",
        ],
    ),
    (
        "Insertar",
        &[
            "Nueva hoja",
            "Duplicar hoja",
            "|",
            "Insertar fila",
            "Insertar columna",
            "|",
            "Funciones",
            "Fecha",
        ],
    ),
    (
        "Fórmulas",
        &[
            "Autosuma",
            "Promedio",
            "Contar",
            "Máximo",
            "Mínimo",
            "|",
            "Funciones",
            "Recalcular",
        ],
    ),
    (
        "Datos",
        &[
            "Abrir",
            "Exportar CSV",
            "|",
            "Rellenar abajo",
            "Rellenar derecha",
            "|",
            "Borrar",
            "Borrar formato",
            "Seleccionar todo",
        ],
    ),
    (
        "Formato",
        &[
            "Tamaño",
            "Negrita",
            "Cursiva",
            "Subrayado",
            "Color de texto",
            "Relleno",
            "|",
            "General",
            "Número",
            "%",
            "Moneda",
            "Fecha",
            "|",
            "Ancho",
            "Alto",
            "Separar",
        ],
    ),
    (
        "Vista",
        &[
            "Cuadrícula",
            "Ir a",
            "Buscar",
            "|",
            "Nueva hoja",
            "Renombrar hoja",
            "Duplicar hoja",
            "Eliminar hoja",
            "|",
            "Claro",
            "Oscuro",
            "Sistema",
        ],
    ),
    (
        "Archivo",
        &[
            "Nuevo",
            "Abrir",
            "Guardar",
            "Guardar como",
            "Exportar CSV",
            "|",
            "Presupuesto de ejemplo",
        ],
    ),
];
fn icon(t: &str) -> &'static str {
    match t {
        "Nuevo" => "document-new-symbolic",
        "Guardar" => "document-save-symbolic",
        "Abrir" => "document-open-symbolic",
        "Deshacer" => "edit-undo-symbolic",
        "Rehacer" => "edit-redo-symbolic",
        "Buscar" => "system-search-symbolic",
        "Copiar" => "edit-copy-symbolic",
        "Cortar" => "edit-cut-symbolic",
        "Pegar" => "edit-paste-symbolic",
        "Negrita" => "format-text-bold-symbolic",
        "Cursiva" => "format-text-italic-symbolic",
        "Subrayado" => "format-text-underline-symbolic",
        "Izquierda" => "format-justify-left-symbolic",
        "Centrar" => "format-justify-center-symbolic",
        "Derecha" => "format-justify-right-symbolic",
        "Borrar" => "edit-delete-symbolic",
        _ => "",
    }
}
impl Ui {
    fn tool(self: &Rc<Self>, key: &'static str) -> Button {
        let b = button(key, icon(key));
        match key {
            "Color de texto" | "Relleno" => {
                let t = if key == "Relleno" { "▰" } else { "A" };
                let col = if key == "Relleno" {
                    "#ffca47"
                } else {
                    "#ef5350"
                };
                let l = Label::new(None);
                l.set_markup(&format!(
                    "<b><span underline=\"double\" underline_color=\"{col}\">{t}</span></b>  ▾"
                ));
                b.set_child(Some(&l))
            }
            "Funciones" => b.set_label("ƒx"),
            "Autosuma" => b.set_label("Σ  Autosuma"),
            "Moneda" => b.set_label("$"),
            _ => {}
        }
        bind(&b, self, move |u| u.action(key));
        b
    }
}
