use super::*;
use records::{Block, Filter, Rule};
use std::collections::BTreeSet;

fn stack() -> Row {
    let b = Row::new(Vertical, 10);
    b.set_margin_start(16);
    b.set_margin_end(16);
    b.set_margin_top(14);
    b.set_margin_bottom(14);
    b
}
fn dropdown(items: &[&str]) -> gtk::DropDown {
    let d = gtk::DropDown::from_strings(items);
    d.set_hexpand(true);
    d
}
fn dialog(u: &Ui, title: &str) -> (gtk::Window, Row) {
    let b = stack();
    let d = gtk::Window::builder()
        .title(title)
        .modal(true)
        .transient_for(&u.win)
        .default_width(430)
        .resizable(false)
        .child(&b)
        .build();
    (d, b)
}
