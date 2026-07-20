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
}
