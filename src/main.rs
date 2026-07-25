mod book;
mod files;
mod grid;
mod install;
mod ribbon;
use adw::prelude::*;
use book::*;
use gtk::{
    Adjustment, ApplicationWindow, Box as Row, Button, DrawingArea, Entry, Label, Orientation::*,
    gdk, gio, glib,
};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    rc::Rc,
};
const ID: &str = "io.github.exo273.HelionSheets";
fn data() -> PathBuf {
    glib::user_data_dir().join("helion-sheets")
}
type Pos = (i32, i32);
struct Ui {
    win: ApplicationWindow,
    book: RefCell<Book>,
    path: RefCell<Option<PathBuf>>,
    original: Option<PathBuf>,
    stamp: RefCell<Option<String>>,
    dirty: Cell<bool>,
    title: Label,
    grid: DrawingArea,
    h: Adjustment,
    v: Adjustment,
    zoom: Cell<f64>,
    anchor: Cell<Pos>,
    end: Cell<Pos>,
    fx: Entry,
    name: Entry,
    status: Label,
    stats: Label,
    sheets: Row,
    editing: Cell<bool>,
    sheet: Cell<u32>,
    active: RefCell<Vec<(&'static str, Button)>>,
    gridlines: Cell<bool>,
    clip: RefCell<Option<(String, serde_json::Value)>>,
    saving: Cell<bool>,
    allow_close: Cell<bool>,
}
thread_local! {static OPEN:RefCell<Vec<Rc<Ui>>>=const{RefCell::new(Vec::new())};}
fn button(name: &str, icon: &str) -> Button {
    let b = if icon.is_empty() {
        Button::with_label(name)
    } else {
        Button::from_icon_name(icon)
    };
    b.set_tooltip_text(Some(name));
    b.set_focus_on_click(false);
    b.add_css_class("flat");
    b
}
fn bind(b: &Button, u: &Rc<Ui>, f: impl Fn(&Rc<Ui>) + 'static) {
    let weak = Rc::downgrade(u);
    b.connect_clicked(move |_| {
        if let Some(u) = weak.upgrade() {
            f(&u)
        }
    });
}
fn label(s: &str) -> Label {
    let l = Label::new(Some(s));
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}
impl Ui {
    fn area(&self) -> Area {
        let (r, c) = self.anchor.get();
        let (x, y) = self.end.get();
        area(
            self.sheet.get(),
            r.min(x),
            c.min(y),
            (r - x).abs() + 1,
            (c - y).abs() + 1,
        )
    }
    fn error(&self, e: &str) {
        self.status.set_text(e);
        self.status.set_tooltip_text(Some(e))
    }
    fn caption(&self) {
        let p = self.path.borrow();
        let n = p
            .as_ref()
            .or(self.original.as_ref())
            .and_then(|p| p.file_name()?.to_str())
            .unwrap_or("Sin título");
        let name = format!(
            "{}{n}   ·   Helion Sheets",
            if self.dirty.get() || self.editing.get() {
                "•  "
            } else {
                ""
            }
        );
        self.title.set_text(&name);
        self.win.set_title(Some(&format!("{n} — Helion Sheets")));
    }
    fn commit(&self) -> bool {
        if !self.editing.replace(false) {
            return true;
        }
        let (r, c) = self.anchor.get();
        let s = self.sheet.get();
        let mut m = self.book.borrow_mut();
        let v = self.fx.text();
        if m.get_cell_content(s, r, c).unwrap_or_default() != v.as_str() {
            if let Err(e) = m.set_user_input(s, r, c, v.as_str()) {
                self.editing.set(true);
                self.error(&e);
                return false;
            }
            self.dirty.set(true);
            m.flush_send_queue();
        }
        drop(m);
        self.refresh();
        true
    }
    fn edit(&self, start: Option<&str>) {
        self.fx.grab_focus();
        if let Some(v) = start {
            self.fx.set_text(v);
            self.editing.set(true)
        }
        self.fx.set_position(-1);
        self.caption()
    }
    fn refresh(&self) {
        let a = self.area();
        let m = self.book.borrow();
        let (r, c) = self.anchor.get();
        self.name.set_text(&addr(r, c));
        if !self.editing.get() {
            self.fx
                .set_text(&m.get_cell_content(a.sheet, r, c).unwrap_or_default());
            self.editing.set(false)
        }
        self.caption();
        let mut sum = 0.;
        let mut nums = 0;
        let mut count = 0;
        if i64::from(a.width) * i64::from(a.height) <= 50_000 {
            for i in a.row..a.row + a.height {
                for j in a.column..a.column + a.width {
                    match m.get_model().get_cell_value_by_index(a.sheet, i, j) {
                        Ok(CellValue::Number(v)) => {
                            sum += v;
                            nums += 1;
                            count += 1
                        }
                        Ok(CellValue::None) | Err(_) => {}
                        _ => count += 1,
                    }
                }
            }
        }
        self.stats.set_text(&if nums > 0 {
            format!(
                "Promedio   {:.2}      Recuento   {count}      Suma   {sum:.2}",
                sum / nums as f64
            )
            .replace('.', ",")
        } else if count > 1 {
            format!("Recuento   {count}")
        } else {
            String::new()
        });
        self.error(&if a.width == 1 && a.height == 1 {
            "Listo".into()
        } else {
            format!(
                "{}:{}     ·     {} × {}",
                addr(a.row, a.column),
                addr(a.row + a.height - 1, a.column + a.width - 1),
                a.height,
                a.width
            )
        });
        if let Ok(st) = m.get_cell_style(a.sheet, r, c) {
            for (key, b) in self.active.borrow().iter() {
                let on = match *key {
                    "Negrita" => st.font.b,
                    "Cursiva" => st.font.i,
                    "Subrayado" => st.font.u,
                    "Cuadrícula" => self.gridlines.get(),
                    "Tamaño" => {
                        b.set_label(&format!("{}  ▾", st.font.sz));
                        false
                    }
                    _ => false,
                };
                if on {
                    b.add_css_class("chosen")
                } else {
                    b.remove_css_class("chosen")
                }
            }
        }
        self.grid.queue_draw();
    }
    fn change(&self, f: impl FnOnce(&mut Book, &Area) -> Res<()>) {
        if !self.commit() {
            return;
        }
        let a = self.area();
        if let Err(e) = check(&a) {
            self.error(&e);
            return;
        }
        let mut m = self.book.borrow_mut();
        let result = f(&mut m, &a);
        m.flush_send_queue();
        drop(m);
        if result.is_ok() {
            self.dirty.set(true)
        }
        self.refresh();
        if let Err(e) = result {
            self.error(&e)
        }
    }
    fn select(&self, pos: Pos, extend: bool) {
        if !self.commit() {
            return;
        }
        let p = (pos.0.clamp(1, ROWS), pos.1.clamp(1, COLS));
        if !extend {
            self.anchor.set(p)
        }
        self.end.set(p);
        self.grid.grab_focus();
        self.reveal(p);
        self.refresh()
    }
    fn switch(self: &Rc<Self>, s: u32) {
        if !self.commit() {
            return;
        }
        if self.book.borrow_mut().set_selected_sheet(s).is_err() {
            return;
        }
        self.sheet.set(s);
        self.v.set_value(1.);
        self.h.set_value(1.);
        self.tabs();
        self.select((1, 1), false);
    }
    fn tabs(self: &Rc<Self>) {
        while let Some(w) = self.sheets.first_child() {
            self.sheets.remove(&w)
        }
        for (i, s) in self
            .book
            .borrow()
            .get_worksheets_properties()
            .iter()
            .enumerate()
        {
            if !s.state.eq_ignore_ascii_case("visible") {
                continue;
            }
            let b = button(&s.name, "");
            if self.sheet.get() == i as u32 {
                b.add_css_class("chosen")
            }
            bind(&b, self, move |u| u.switch(i as u32));
            self.sheets.append(&b);
        }
    }
    fn paste(&self, t: &str) {
        let (r, c) = self.anchor.get();
        self.change(|m, a| {
            let end = paste(m, a.sheet, r, c, t, b'\t')?;
            self.end.set(end);
            Ok(())
        });
    }
    fn transcript(&self) -> String {
        let m = self.book.borrow();
        let s = self.sheet.get();
        let (r, c) = dim(&m, s);
        let mut text = format!("{}\n", m.get_worksheets_properties()[s as usize].name);
        for row in 1..=r.min(1000) {
            for column in 1..=c.min(100) {
                let v = value(&m, s, row, column);
                if !v.is_empty() {
                    text.push_str(&format!("{}\t{v}\n", addr(row, column)))
                }
                if text.len() > 128000 {
                    return text;
                }
            }
        }
        text
    }
}
