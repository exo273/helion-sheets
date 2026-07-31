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
    pub fn ribbon(self: &Rc<Self>, bar: &gtk::HeaderBar, root: &Row) {
        for k in ["Nuevo", "Abrir", "Guardar", "Deshacer", "Rehacer"] {
            bar.pack_start(&self.tool(k))
        }
        let save = self.tool("Guardar como");
        save.remove_css_class("flat");
        save.add_css_class("suggested-action");
        bar.pack_end(&save);
        bar.pack_end(&self.tool("Buscar"));
        let tabs = Row::new(Horizontal, 1);
        tabs.add_css_class("tabs");
        root.append(&tabs);
        let strip = Row::new(Horizontal, 2);
        strip.add_css_class("ribbon");
        let frame = gtk::ScrolledWindow::builder()
            .child(&strip)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        root.append(&frame);
        let mut first = None;
        for &(title, items) in TABS {
            let b = gtk::ToggleButton::with_label(title);
            b.add_css_class("flat");
            b.set_group(first.as_ref());
            b.set_focus_on_click(false);
            tabs.append(&b);
            let w = Rc::downgrade(self);
            let row = strip.clone();
            let scroll = frame.clone();
            b.connect_toggled(move |b| {
                if b.is_active()
                    && let Some(u) = w.upgrade()
                {
                    while let Some(c) = row.first_child() {
                        row.remove(&c)
                    }
                    u.active.borrow_mut().clear();
                    for &key in items {
                        if key == "|" {
                            row.append(&gtk::Separator::new(Vertical));
                            continue;
                        }
                        let t = u.tool(key);
                        row.append(&t);
                        u.active.borrow_mut().push((key, t));
                    }
                    scroll.hadjustment().set_value(0.);
                    u.refresh();
                }
            });
            if first.is_none() {
                first = Some(b.clone());
                b.set_active(true)
            }
        }
    }
    pub fn context(self: &Rc<Self>, x: f64, y: f64) {
        let p = gtk::Popover::new();
        let list = Row::new(Vertical, 2);
        for k in [
            "Copiar",
            "Cortar",
            "Pegar",
            "Insertar fila",
            "Insertar columna",
            "Eliminar fila",
            "Eliminar columna",
            "Borrar",
            "Relleno",
        ] {
            let b = button(k, "");
            let row = Row::new(Horizontal, 10);
            let i = if k.starts_with("Insertar") {
                "list-add-symbolic"
            } else if k.starts_with("Eliminar") {
                "list-remove-symbolic"
            } else if k == "Relleno" {
                "applications-graphics-symbolic"
            } else {
                icon(k)
            };
            row.append(&gtk::Image::from_icon_name(i));
            row.append(&label(k));
            b.set_child(Some(&row));
            let pop = p.downgrade();
            bind(&b, self, move |u| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown()
                }
                u.action(k)
            });
            list.append(&b);
        }
        p.set_child(Some(&list));
        p.set_parent(&self.grid);
        p.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        p.connect_closed(|p| p.unparent());
        p.popup()
    }
    #[allow(deprecated)]
    fn prompt(
        self: &Rc<Self>,
        title: &str,
        default: &str,
        apply: impl Fn(&Rc<Ui>, &str) + 'static,
    ) {
        let d = gtk::Dialog::builder()
            .title(title)
            .modal(true)
            .transient_for(&self.win)
            .default_width(350)
            .build();
        let e = Entry::builder()
            .text(default)
            .activates_default(true)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        d.content_area().append(&e);
        d.add_button("Cancelar", gtk::ResponseType::Cancel);
        d.add_button("Aceptar", gtk::ResponseType::Accept);
        d.set_default_response(gtk::ResponseType::Accept);
        let w = Rc::downgrade(self);
        d.connect_response(move |d, res| {
            if res == gtk::ResponseType::Accept
                && let Some(u) = w.upgrade()
            {
                apply(&u, e.text().trim())
            }
            d.close()
        });
        d.present()
    }
    fn style(&self, k: &str, v: &str) {
        self.change(|m, a| m.update_range_style(a, k, v))
    }
    fn copy(&self, cut: bool) -> Res<()> {
        let a = self.area();
        check(&a)?;
        let mut m = self.book.borrow_mut();
        m.set_selected_cell(a.row, a.column)?;
        m.set_selected_range(
            a.row,
            a.column,
            a.row + a.height - 1,
            a.column + a.width - 1,
        )?;
        let obj = serde_json::to_value(m.copy_to_clipboard()?).map_err(|e| e.to_string())?;
        let t = obj["csv"].as_str().ok_or("No se pudo copiar")?.to_string();
        self.grid.clipboard().set_text(&t);
        self.clip.replace(Some((t, obj)));
        if cut {
            drop(m);
            self.change(|m, a| m.range_clear_contents(a))
        }
        Ok(())
    }
    fn clipboard(self: &Rc<Self>) {
        let u = self.clone();
        let pos = u.anchor.get();
        let s = u.sheet.get();
        glib::spawn_future_local(async move {
            let Ok(Some(t)) = u.grid.clipboard().read_text_future().await else {
                u.error("No hay texto en el portapapeles");
                return;
            };
            if pos != u.anchor.get() || s != u.sheet.get() {
                return;
            }
            if let Some((old, v)) = u.clip.borrow().as_ref()
                && old == &t
            {
                u.change(|m, _| {
                    let from = v["sheet"].as_u64().ok_or("Origen inválido")? as u32;
                    let range: (i32, i32, i32, i32) =
                        serde_json::from_value(v["range"].clone()).map_err(|e| e.to_string())?;
                    let data =
                        serde_json::from_value(v["data"].clone()).map_err(|e| e.to_string())?;
                    check(&area(
                        s,
                        pos.0,
                        pos.1,
                        range.2 - range.0 + 1,
                        range.3 - range.1 + 1,
                    ))?;
                    m.set_selected_cell(pos.0, pos.1)?;
                    m.paste_from_clipboard(from, range, &data, false)
                })
            } else {
                u.paste(&t)
            }
        });
    }
    fn function(&self, k: &str) {
        let a = self.area();
        let last = a.row + a.height - 1;
        let col = a.column + a.width - 1;
        let (start, stop, target) = if a.height > 1 {
            ((a.row, a.column), (last, col), (last + 1, a.column))
        } else if a.width > 1 {
            ((a.row, a.column), (last, col), (last, col + 1))
        } else {
            let m = self.book.borrow();
            let mut r = a.row;
            while r > 1 && !value(&m, a.sheet, r - 1, col).is_empty() {
                r -= 1
            }
            if r == a.row {
                drop(m);
                self.edit(Some(&format!("={k}(")));
                return;
            }
            ((r, col), (a.row - 1, col), (a.row, col))
        };
        if target.0 > ROWS || target.1 > COLS {
            return;
        }
        self.select(target, false);
        self.edit(Some(&format!(
            "={k}({}:{})",
            addr(start.0, start.1),
            addr(stop.0, stop.1)
        )));
    }
}
