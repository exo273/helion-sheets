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
