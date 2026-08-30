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
fn apply(d: &gtk::Window, b: &Row, title: &str, f: impl Fn() -> Res<()> + 'static) {
    let error = label("");
    error.add_css_class("error");
    error.set_visible(false);
    b.append(&error);
    let btn = Button::with_label(title);
    btn.add_css_class("suggested-action");
    b.append(&btn);
    let w = d.downgrade();
    btn.connect_clicked(move |_| match f() {
        Ok(()) => {
            if let Some(d) = w.upgrade() {
                d.close()
            }
        }
        Err(e) => {
            error.set_text(&e);
            error.set_visible(true)
        }
    });
    d.present()
}
fn heading(m: &Book, s: u32, r: i32, c: i32) -> String {
    let t = value(m, s, r, c);
    let short: String = t.chars().take(20).collect();
    if short.is_empty() {
        col(c)
    } else {
        format!("{}   ·   {}", col(c), short)
    }
}
fn pop(u: &Ui, b: &Row, x: f64, y: f64) -> gtk::Popover {
    let p = gtk::Popover::new();
    p.set_parent(&u.grid);
    p.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    p.set_child(Some(b));
    p.connect_closed(|p| p.unparent());
    p
}
fn scroll(b: &Row) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .min_content_width(245)
        .max_content_height(280)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(b)
        .build()
}
