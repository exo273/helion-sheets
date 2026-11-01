use super::*;
use records::Block;
const NAME: &str = "_xlnm.Print_Area";
fn defined(m: &Book, s: u32) -> Option<String> {
    m.get_defined_name_list()
        .into_iter()
        .find(|(name, i, _)| *i == Some(s) && name.eq_ignore_ascii_case(NAME))
        .map(|x| x.2)
}
fn parse_area(t: &str, s: u32) -> Option<Area> {
    if t.matches('!').count() > 1 {
        return None;
    }
    let t = t.rsplit('!').next()?.replace('$', "");
    let (a, b) = t.split_once(':').unwrap_or((&t, &t));
    let (r, c) = parse(a)?;
    let (x, y) = parse(b)?;
    (x >= r && y >= c).then(|| area(s, r, c, x - r + 1, y - c + 1))
}
fn set_area(m: &mut Book, a: &Area, clear: bool) -> Res<()> {
    let s = a.sheet;
    let scope = Some(s);
    if clear {
        return m.delete_defined_name(NAME, scope);
    }
    let name = m.get_model().workbook.worksheets[s as usize]
        .name
        .replace(char::from(39), "''");
    let range = format!(
        "'{name}'!${}${}:${}${}",
        col(a.column),
        a.row,
        col(a.column + a.width - 1),
        a.row + a.height - 1
    );
    if defined(m, s).is_some() {
        m.update_defined_name(NAME, scope, NAME, scope, &range)
    } else {
        m.new_defined_name(NAME, scope, &range)
    }
}

#[test]
fn print_range() {
    let mut m = overview().unwrap();
    let a = area(0, 2, 1, 8, 5);
    set_area(&mut m, &a, false).unwrap();
    let mut m = decode(&encode(&m).unwrap()).unwrap();
    let t = defined(&m, 0).unwrap();
    eprintln!("área {t}");
    assert_eq!(Block::from(&parse_area(&t, 0).unwrap()), Block::from(&a));
    set_area(&mut m, &area(0, 1, 1, 2, 2), false).unwrap();
    set_area(&mut m, &a, true).unwrap();
    assert!(defined(&m, 0).is_none());
}

use grid::Axis;
use gtk::cairo::Context;
const MM: f64 = 72. / 25.4;
const PAPER: [(&str, f64, f64); 6] = [
    ("A4", 210., 297.),
    ("Carta", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Oficio", 215.9, 330.2),
    ("A3", 297., 420.),
    ("A5", 148., 210.),
];
#[derive(Default, Clone, Copy)]
struct Options {
    paper: usize,
    landscape: bool,
    margin: f64,
    fit: u32,
    lines: bool,
    repeat: bool,
    numbers: bool,
    charts: bool,
}
struct Band {
    origin: f64,
    len: f64,
    cells: Axis,
}
fn bands(cells: Axis, total: f64, limit: f64) -> Vec<Band> {
    let mut out = vec![];
    let mut origin = 0.;
    let mut current = vec![];
    for (i, start, size) in cells {
        if start + size - origin > limit + 0.0001 && !current.is_empty() {
            out.push(Band {
                origin,
                len: start - origin,
                cells: std::mem::take(&mut current),
            });
            origin = start;
        }
        current.push((i, start - origin, size));
    }
    while total - origin > limit + 0.0001 {
        out.push(Band {
            origin,
            len: limit,
            cells: std::mem::take(&mut current),
        });
        origin += limit;
    }
    if total > origin {
        out.push(Band {
            origin,
            len: total - origin,
            cells: current,
        });
    }
    out
}
fn dimensions(from: i32, to: i32, dim: impl Fn(i32) -> f64) -> (Axis, f64) {
    let mut cells = vec![];
    let mut pos = 0.;
    for i in from..=to {
        let size = dim(i).round();
        if size > 0. && size.is_finite() {
            cells.push((i, pos, size));
            pos += size;
        }
    }
    (cells, pos)
}
fn offset(axis: &Axis, n: i32) -> Option<f64> {
    axis.get(axis.partition_point(|x| x.0 < n)).map(|x| x.1)
}
struct Plan {
    opt: Options,
    w: f64,
    h: f64,
    k: f64,
    x: Vec<Band>,
    y: Vec<Band>,
    header: Option<(i32, f64, f64)>,
    objects: Vec<(usize, f64, f64)>,
}
impl Plan {
    fn new(m: &Book, a: &Area, auto: bool, opt: Options) -> Res<Self> {
        let s = a.sheet;
        let mut b = Block::from(a);
        let charts = m
            .settings(s)
            .filter(|_| opt.charts)
            .map(|d| d.charts.as_slice())
            .unwrap_or_default();
        if auto {
            for ch in charts {
                b.right = b.right.max(ch.anchor.1);
                b.bottom = b.bottom.max(ch.anchor.0);
            }
        }
        if i64::from(b.bottom - b.top + 1) * i64::from(b.right - b.left + 1) > 2_000_000 {
            return Err("Elige un área de hasta dos millones de celdas.".into());
        }
        let (cols, mut width) =
            dimensions(b.left, b.right, |i| m.get_column_width(s, i).unwrap_or(90.));
        let (mut rows, mut height) = dimensions(b.top, b.bottom, |i| {
            if m.hidden.contains(&i) {
                0.
            } else {
                m.get_row_height(s, i).unwrap_or(25.)
            }
        });
        if rows.is_empty() || cols.is_empty() {
            return Err("No hay celdas visibles.".into());
        }
        let mut objects = vec![];
        for (i, ch) in charts.iter().enumerate() {
            let (r, c) = ch.anchor;
            if b.contains(r, c)
                && let (Some(x), Some(y)) = (offset(&cols, c), offset(&rows, r))
            {
                objects.push((i, x + 6., y + 6.));
                if auto {
                    width = width.max(x + charts::W + 12.);
                    height = height.max(y + charts::H + 12.);
                }
            }
        }
        let (_, mut w, mut h) = PAPER[opt.paper];
        if opt.landscape {
            std::mem::swap(&mut w, &mut h);
        }
        w *= MM;
        h *= MM;
        let pw = w - 2. * opt.margin;
        let ph = h - 2. * opt.margin - if opt.numbers { 18. } else { 0. };
        let header = (opt.repeat && rows.len() > 1).then(|| rows.remove(0));
        let head = header.map_or(0., |x| x.2);
        for row in &mut rows {
            row.1 -= head;
        }
        let max_size = |v: &Axis| v.iter().map(|t| t.2).fold(1., f64::max);
        let mut k = 0.75_f64
            .min(pw / max_size(&cols))
            .min(ph / (head + max_size(&rows)));
        if opt.fit != 1 {
            k = k.min(pw / width)
        }
        if opt.fit == 2 {
            k = k.min(ph / height)
        }
        if !k.is_finite()
            || k <= 0.
            || pw / k < 1.
            || ph / k - head < 1.
            || (width * k / pw).ceil().max(1.) * ((height - head) / (ph / k - head)).ceil() > 2004.
        {
            return Err("Demasiadas páginas. Reduce el área o ajusta la escala.".into());
        }
        let x = bands(cols, width, pw / k);
        let y = bands(rows, height - head, ph / k - head);
        if x.is_empty() || y.is_empty() || x.len() * y.len() > 2000 {
            return Err("Ajusta el área para imprimir entre 1 y 2000 páginas.".into());
        }
        Ok(Self {
            opt,
            w,
            h,
            k,
            x,
            y,
            header,
            objects,
        })
    }
    fn count(&self) -> usize {
        self.x.len() * self.y.len()
    }
    fn draw(&self, u: &Ui, c: &Context, n: usize) {
        let x = &self.x[n / self.y.len()];
        let y = &self.y[n % self.y.len()];
        let _ = c.save();
        c.rectangle(0., 0., self.w, self.h);
        c.clip();
        c.set_source_rgb(1., 1., 1.);
        let _ = c.paint();
        if self.opt.numbers {
            let l = pangocairo::functions::create_layout(c);
            l.set_font_description(Some(&gtk::pango::FontDescription::from_string("Sans 10px")));
            l.set_text(&format!("{}   /   {}", n + 1, self.count()));
            grid::color(c, "#53616a");
            c.move_to(
                (self.w - l.pixel_size().0 as f64) / 2.,
                self.h - self.opt.margin - 10.,
            );
            pangocairo::functions::show_layout(c, &l);
        }
        c.translate(self.opt.margin, self.opt.margin);
        c.scale(self.k, self.k);
        let head = self.header.map_or(0., |v| v.2);
        let mut rows: Axis = self.header.into_iter().collect();
        rows.extend(y.cells.iter().map(|&(i, pos, h)| (i, pos + head, h)));
        if !rows.is_empty() && !x.cells.is_empty() {
            u.paint_grid(c, x.cells.clone(), rows, Some(self.opt.lines));
        }
        let start = if n.is_multiple_of(self.y.len()) {
            0.
        } else {
            head
        };
        c.rectangle(0., start, x.len, y.len + head - start);
        c.clip();
        let m = u.book.borrow();
        let s = u.sheet.get();
        if let Some(d) = m.settings(s) {
            for &(i, left, top) in &self.objects {
                let dx = left - x.origin;
                let dy = top - y.origin;
                if dx < x.len
                    && dy < y.len + head
                    && dx + charts::W > 0.
                    && dy + charts::H > start
                    && let Some(ch) = d.charts.get(i)
                {
                    let _ = c.save();
                    c.translate(dx, dy);
                    charts::render(c, ch, &ch.points(&m, s, true));
                    let _ = c.restore();
                }
            }
        }
        let _ = c.restore();
    }
    async fn pdf(&self, u: &Ui, window: Option<&gtk::Window>) -> Res<Vec<u8>> {
        let err = |e: gtk::cairo::Error| e.to_string();
        let surface =
            gtk::cairo::PdfSurface::for_stream(self.w, self.h, Vec::<u8>::new()).map_err(err)?;
        let c = Context::new(&surface).map_err(err)?;
        for n in 0..self.count() {
            if let Some(w) = window {
                w.set_title(Some(&format!(
                    "Exportando PDF   ·   {} / {}",
                    n + 1,
                    self.count()
                )));
                glib::timeout_future(std::time::Duration::from_millis(1)).await;
                if !w.is_visible() {
                    return Err("Exportación cancelada".into());
                }
            }
            self.draw(u, &c, n);
            c.show_page().map_err(err)?;
        }
        drop(c);
        let data = surface.finish_output_stream().map_err(|e| e.to_string())?;
        Ok(*data
            .downcast::<Vec<u8>>()
            .map_err(|_| "No se pudo crear el PDF")?)
    }
}

#[allow(deprecated)]
fn operation(u: &Rc<Ui>, plan: Rc<Plan>, current: usize) -> gtk::PrintOperation {
    let setup = gtk::PageSetup::new();
    let (name, w, h) = PAPER[plan.opt.paper];
    setup.set_paper_size(&gtk::PaperSize::new_custom(
        "helion",
        name,
        w,
        h,
        gtk::Unit::Mm,
    ));
    if plan.opt.landscape {
        setup.set_orientation(gtk::PageOrientation::Landscape)
    }
    let op = gtk::PrintOperation::new();
    op.set_default_page_setup(Some(&setup));
    op.set_use_full_page(true);
    op.set_unit(gtk::Unit::Points);
    op.set_n_pages(plan.count() as i32);
    op.set_current_page(current as i32);
    let ui = u.clone();
    op.connect_draw_page(move |_, ctx, i| {
        let c = ctx.cairo_context();
        let k = (ctx.width() / plan.w).min(ctx.height() / plan.h);
        c.scale(k, k);
        plan.draw(&ui, &c, i as usize)
    });
    op
}
#[allow(deprecated)]
fn send_print(u: &Rc<Ui>, parent: &gtk::Window, plan: Rc<Plan>, current: usize) {
    let op = operation(u, plan, current);
    match op.run(gtk::PrintOperationAction::PrintDialog, Some(parent)) {
        Ok(gtk::PrintOperationResult::Apply) => parent.close(),
        Err(e) => gtk::AlertDialog::builder()
            .message("No se pudo imprimir")
            .detail(e.to_string())
            .build()
            .show(Some(parent)),
        _ => {}
    }
}
async fn export(u: Rc<Ui>, window: gtk::Window, plan: Rc<Plan>) -> Res<()> {
    let filter = gtk::FileFilter::new();
    filter.add_suffix("pdf");
    let name = u.book.borrow().get_worksheets_properties()[u.sheet.get() as usize]
        .name
        .clone();
    let chooser = gtk::FileDialog::builder()
        .title("Exportar PDF")
        .initial_name(format!("{name}.pdf"))
        .default_filter(&filter)
        .build();
    let file = match chooser.save_future(Some(&window)).await {
        Ok(f) => f,
        Err(e) if e.matches(gtk::DialogError::Dismissed) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let mut p = file.path().ok_or("Elige una carpeta local")?;
    if !p.extension().is_some_and(|v| v.eq_ignore_ascii_case("pdf")) {
        p.as_mut_os_string().push(".pdf");
        if p.exists() {
            return Err("Ya existe ese PDF. Elige otro nombre.".into());
        }
    }
    let child = window.child().ok_or("Vista previa cerrada")?;
    child.set_sensitive(false);
    let result = plan.pdf(&u, Some(&window)).await;
    if !window.is_visible() {
        return Ok(());
    }
    window.set_title(Some("Vista previa de impresión"));
    child.set_sensitive(true);
    let bytes = result?;
    gio::File::for_path(p)
        .replace_contents_future(bytes, None, false, gio::FileCreateFlags::PRIVATE)
        .await
        .map_err(|(_, e)| e.to_string())?;
    u.error(&format!("PDF exportado   ·   {} pág.", plan.count()));
    window.close();
    Ok(())
}

impl Ui {
    pub fn set_print_area(&self, clear: bool) {
        let a = self.area();
        let mut m = self.book.borrow_mut();
        if clear && defined(&m, a.sheet).is_none() {
            self.error("La hoja no tiene área de impresión");
            return;
        }
        if let Err(e) = set_area(&mut m, &a, clear) {
            self.alert(&e);
            return;
        }
        drop(m);
        self.changed(1);
        if clear {
            self.error("Área de impresión eliminada")
        } else {
            self.error(&format!("Área de impresión   ·   {}", range(&a)))
        }
    }
}
