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
    ("Macros", "Alt+F8"),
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
    } else if m.rule(a.sheet, r, c).is_some_and(records::Rule::is_list) {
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
    // Horizontal jumps need only the current row, even on million-row sheets.
    if !vertical {
        let cells = ws
            .sheet_data
            .cells_in_row_between(r, next.min(boundary), next.max(boundary));
        let mut occupied = cells
            .filter(|(_, v)| !matches!(v.as_ref(), EmptyCell { .. }))
            .map(|(col, _)| col);
        let target = if dir > 0 {
            occupied.next()
        } else {
            occupied.last()
        };
        return (r, target.unwrap_or(boundary));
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
    pub fn extra_key(self: &Rc<Self>, k: K, mods: M) -> bool {
        if mods.intersects(M::SUPER_MASK | M::META_MASK) {
            return false;
        }
        let ctrl = mods.contains(M::CONTROL_MASK);
        let shift = mods.contains(M::SHIFT_MASK);
        let alt = mods.contains(M::ALT_MASK);
        let s = self.sheet.get();
        let (r, c) = self.end.get();
        let action = match k.to_lower() {
            K::Down if alt && !ctrl => {
                let (x, y) = self.menu_pos();
                let (r, c) = self.anchor.get();
                let m = self.book.borrow();
                let filter = m
                    .settings(s)
                    .and_then(|d| d.filter.as_ref())
                    .is_some_and(|f| f.block.contains(r, c));
                let list = m.rule(s, r, c).is_some_and(records::Rule::is_list);
                drop(m);
                if list {
                    self.choices(r, c, x, y)
                } else if filter {
                    self.filter_pop(c, x, y)
                }
                return list || filter;
            }
            K::F8 if alt && !ctrl && !shift => "Macros",
            K::equal | K::plus if alt && !ctrl => "Autosuma",
            _ if alt => return false,
            K::Menu | K::F10 if k == K::Menu || shift => {
                let (x, y) = self.menu_pos();
                self.context(x, y);
                return true;
            }
            K::F1 => "Atajos de teclado",
            K::F5 => "Ir a",
            K::F11 if shift && !ctrl => "Nueva hoja",
            K::F12 => "Guardar como",
            K::d if ctrl && !shift => "Rellenar abajo",
            K::r if ctrl && !shift => "Rellenar derecha",
            K::_1 if ctrl && !shift => {
                let (x, y) = self.menu_pos();
                self.menu(
                    &self.grid,
                    x,
                    y,
                    &[
                        "General",
                        "Número",
                        "Moneda",
                        "%",
                        "Fecha",
                        "|",
                        "Negrita",
                        "Cursiva",
                        "Subrayado",
                        "Color de texto",
                        "Relleno",
                        "Borrar formato",
                    ],
                );
                return true;
            }
            K::Page_Up | K::Page_Down if ctrl => {
                let dir = if k == K::Page_Up { -1 } else { 1 };
                let sheets = self.book.borrow().get_worksheets_properties();
                let mut i = s as i32 + dir;
                while let Some(sheet) = sheets.get(i as usize) {
                    if sheet.state.eq_ignore_ascii_case("visible") {
                        self.switch(i as u32);
                        break;
                    }
                    i += dir;
                }
                return true;
            }
            K::space if ctrl && shift => "Seleccionar todo",
            K::space if ctrl || shift => {
                let (h, w) = dim(&self.book.borrow(), s);
                let a = self.area();
                if ctrl {
                    self.select((1, a.column), false);
                    self.select((h, a.column + a.width - 1), true)
                } else {
                    self.select((a.row, 1), false);
                    self.select((a.row + a.height - 1, w), true)
                }
                return true;
            }
            K::Up | K::Down | K::Left | K::Right if ctrl => {
                let p = edge(
                    &self.book.borrow(),
                    s,
                    (r, c),
                    matches!(k, K::Up | K::Down),
                    if matches!(k, K::Up | K::Left) { -1 } else { 1 },
                );
                self.select(p, shift);
                return true;
            }
            _ => return false,
        };
        self.action(action);
        true
    }
    pub fn context(self: &Rc<Self>, x: f64, y: f64) {
        let (r, c) = self.hit(x, y);
        let a = self.area();
        let mut items = vec!["Cortar", "Copiar", "Pegar", "|"];
        if r == 0 && c != 0 {
            items.extend([
                "Insertar columna",
                "Eliminar columna",
                "Ancho",
                "|",
                "Ordenar",
                "Filtro",
            ])
        } else if c == 0 && r != 0 {
            items.extend([
                "Insertar fila",
                "Eliminar fila",
                "Alto",
                "|",
                "Borrar",
                "Borrar formato",
            ])
        } else {
            if a.height == 1 && a.width == 1 {
                if self
                    .book
                    .borrow()
                    .get_model()
                    .effective_link(a.sheet, a.row, a.column)
                    .is_some()
                {
                    items.push("Abrir enlace")
                }
                items.push("Editar celda")
            } else {
                if a.height > 1 {
                    items.push("Rellenar abajo")
                }
                if a.width > 1 {
                    items.push("Rellenar derecha")
                }
                items.push("Área de impresión")
            }
            items.extend([
                "Borrar",
                "Borrar formato",
                "|",
                "Insertar fila",
                "Insertar columna",
                "Eliminar fila",
                "Eliminar columna",
                "|",
                "Formato",
                "Ordenar",
                "Filtro",
                "Validación",
            ]);
            if self
                .book
                .borrow()
                .settings(a.sheet)
                .and_then(|d| d.pivot.as_ref())
                .is_some()
            {
                items.push("Actualizar resumen")
            } else if a.width > 1 && a.height > 1 {
                items.push("Tabla dinámica")
            }
        }
        self.menu(&self.grid, x, y, &items);
    }
    fn menu(
        self: &Rc<Self>,
        anchor: &impl IsA<gtk::Widget>,
        x: f64,
        y: f64,
        items: &[&'static str],
    ) {
        let p = gtk::Popover::new();
        let list = Row::new(Vertical, 1);
        let mut first = None;
        for &k in items {
            if k == "|" {
                list.append(&gtk::Separator::new(Horizontal));
                continue;
            }
            let b = button(tr(k), "");
            b.add_css_class("menu-item");
            let row = Row::new(Horizontal, 10);
            let icon = match k {
                "Abrir enlace" => "insert-link-symbolic",
                "Editar celda" | "Renombrar hoja" => "document-edit-symbolic",
                "Insertar fila" | "Insertar columna" | "Nueva hoja" => "list-add-symbolic",
                "Eliminar fila" | "Eliminar columna" | "Eliminar hoja" => "list-remove-symbolic",
                "Duplicar hoja" => "edit-copy-symbolic",
                "Rellenar abajo" => "go-down-symbolic",
                "Rellenar derecha" => "go-next-symbolic",
                "Área de impresión" => "document-print-symbolic",
                "Ordenar" => "view-sort-ascending-symbolic",
                "Filtro" => "view-filter-symbolic",
                "Validación" => "object-select-symbolic",
                "Actualizar resumen" => "view-refresh-symbolic",
                "Tabla dinámica" => "view-grid-symbolic",
                "Borrar formato" => "edit-clear-symbolic",
                "Formato" | "Color de texto" | "Relleno" => "applications-graphics-symbolic",
                "Fecha" => "x-office-calendar-symbolic",
                "Ancho" => "go-next-symbolic",
                "Alto" => "go-up-symbolic",
                _ => ribbon::icon(k),
            };
            if !icon.is_empty() {
                row.append(&gtk::Image::from_icon_name(icon))
            }
            let l = Label::new(Some(tr(k)));
            l.set_hexpand(true);
            l.set_xalign(0.);
            row.append(&l);
            if let Some(keys) = hint(k) {
                let key = Label::new(Some(keys));
                key.add_css_class("dim-label");
                row.append(&key)
            }
            b.set_child(Some(&row));
            let pop = p.downgrade();
            bind(&b, self, move |u| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown()
                }
                u.grid.grab_focus();
                match k {
                    "Abrir enlace" => {
                        let (r, c) = u.anchor.get();
                        u.follow(r, c);
                    }
                    "Editar celda" => u.edit(None),
                    "Formato" => {
                        u.extra_key(K::_1, M::CONTROL_MASK);
                    }
                    _ => u.action(k),
                }
            });
            if first.is_none() {
                first = Some(b.clone())
            }
            list.append(&b);
        }
        let sc = gtk::ScrolledWindow::builder()
            .propagate_natural_width(true)
            .propagate_natural_height(true)
            .max_content_height((self.win.height() - 120).clamp(200, 610))
            .child(&list)
            .build();
        p.set_child(Some(&sc));
        p.set_parent(anchor);
        p.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        p.connect_closed(|p| p.unparent());
        p.popup();
        if let Some(b) = first {
            b.grab_focus();
        }
    }
    pub fn sheet_menu(self: &Rc<Self>, btn: &Button, i: u32) {
        let open = {
            let weak = Rc::downgrade(self);
            move |x: f64, y: f64| {
                if let Some(u) = weak.upgrade()
                    && u.commit()
                {
                    if u.sheet.get() != i {
                        u.switch(i)
                    }
                    let mut child = u.sheets.first_child();
                    while let Some(w) = child {
                        if w.has_css_class("chosen") {
                            u.menu(
                                &w,
                                x,
                                y,
                                &[
                                    "Nueva hoja",
                                    "Renombrar hoja",
                                    "Duplicar hoja",
                                    "|",
                                    "Eliminar hoja",
                                ],
                            );
                            break;
                        }
                        child = w.next_sibling()
                    }
                }
            }
        };
        let keys = gtk::EventControllerKey::new();
        let by_key = open.clone();
        keys.connect_key_pressed(move |_, k, _, mods| {
            if k == K::Menu || k == K::F10 && mods.contains(M::SHIFT_MASK) {
                by_key(10., 10.);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        btn.add_controller(keys);
        let click = gtk::GestureClick::new();
        click.set_button(3);
        click.connect_pressed(move |g, _, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            open(x, y);
        });
        btn.add_controller(click);
    }
}

#[test]
fn jumps_and_descriptions() {
    let mut m = empty();
    paste(&mut m, 0, 2, 2, "A\t1\t2\t\t4\nB\t5\nC\t6", 9).unwrap();
    assert_eq!(edge(&m, 0, (2, 2), false, 1), (2, 4));
    assert_eq!(edge(&m, 0, (2, 4), false, 1), (2, 6));
    assert_eq!(edge(&m, 0, (2, 6), false, -1), (2, 4));
    assert_eq!(edge(&m, 0, (4, 2), true, 1), (ROWS, 2));
    assert_eq!(edge(&m, 0, (2, 6), false, 1), (2, COLS));
    assert_eq!(edge(&m, 0, (2, COLS), false, -1), (2, 6));
    m.hidden.insert(4);
    assert_eq!(edge(&m, 0, (ROWS, 2), true, -1), (3, 2));
    let v = describe(&m, &area(0, 2, 2, 2, 2), (3, 3));
    assert!(v.contains("B2:C3") && v.contains("C3, 5"));
}
