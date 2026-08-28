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
