use super::*;
use gtk::cairo::Context;
use ironcalc::base::types::{Color, HorizontalAlignment as Align};
const X: f64 = 52.;
const Y: f64 = 29.;
type Axis = Vec<(i32, f64, f64)>;
fn axis(start: i32, limit: i32, offset: f64, size: f64, dim: impl Fn(i32) -> f64) -> Axis {
    let mut v = vec![];
    let mut x = offset;
    for i in start..=limit {
        if x >= size {
            break;
        }
        let n = dim(i);
        if n <= 0. {
            if i - start > 10000 {
                break;
            }
            continue;
        }
        v.push((i, x, n));
        x += n;
    }
    v
}
fn color(cr: &Context, s: &str) {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    cr.set_source_rgb(
        ((n >> 16) & 255) as f64 / 255.,
        ((n >> 8) & 255) as f64 / 255.,
        (n & 255) as f64 / 255.,
    );
}
fn rect(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();
}
fn ink(m: &Book, c: &Color, default: &str) -> String {
    if matches!(c, Color::None) {
        default.into()
    } else {
        m.resolve_color(c)
    }
}
impl Ui {
    fn axes(&self) -> (Axis, Axis) {
        let m = self.book.borrow();
        let s = self.sheet.get();
        let z = self.zoom.get();
        let cols = axis(
            self.h.value() as i32,
            COLS,
            X,
            self.grid.width() as f64,
            |c| (m.get_column_width(s, c).unwrap_or(90.) * z).round(),
        );
        let rows = axis(
            self.v.value() as i32,
            ROWS,
            Y,
            self.grid.height() as f64,
            |r| (m.get_row_height(s, r).unwrap_or(25.) * z).round(),
        );
        (cols, rows)
    }
    pub fn reveal(&self, (r, c): Pos) {
        let (cols, rows) = self.axes();
        for (n, v, adj, size) in [
            (c, cols, &self.h, self.grid.width()),
            (r, rows, &self.v, self.grid.height()),
        ] {
            if n < adj.value() as i32 {
                adj.set_value(n as f64)
            } else if !v.iter().any(|(i, x, w)| *i == n && x + w <= size as f64) {
                adj.set_value((n - v.len() as i32 + 2).clamp(1, n) as f64);
            }
        }
    }
    fn hit(&self, x: f64, y: f64) -> Pos {
        let (cols, rows) = self.axes();
        let find = |a: Axis, p: f64| {
            a.into_iter()
                .find(|(_, t, w)| p >= *t && p < t + w)
                .map(|v| v.0)
                .unwrap_or(0)
        };
        (find(rows, y), find(cols, x))
    }
    fn draw(&self, cr: &Context) {
        let (cols, rows) = self.axes();
        let m = self.book.borrow();
        let s = self.sheet.get();
        let z = self.zoom.get();
        let a = self.area();
        let dark = adw::StyleManager::default().is_dark();
        let (paper, fg, head, lines, sel, accent) = if dark {
            (
                "#202225", "#e8eaec", "#292c2f", "#393c40", "#164b41", "#39d7a7",
            )
        } else {
            (
                "#ffffff", "#222b33", "#f5f6f7", "#e2e5e7", "#d2f4e9", "#00835f",
            )
        };
        color(cr, paper);
        let _ = cr.paint();
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_single_paragraph_mode(true);
        let print = |txt: &str,
                     x: f64,
                     y: f64,
                     w: f64,
                     h: f64,
                     align: i32,
                     font: &str,
                     size: f64,
                     bold: bool,
                     italic: bool,
                     under: bool| {
            if w < 9. || txt.is_empty() {
                return;
            }
            let mut fd = gtk::pango::FontDescription::new();
            fd.set_family(font);
            fd.set_absolute_size(size * 1024.);
            if bold {
                fd.set_weight(gtk::pango::Weight::Bold)
            }
            if italic {
                fd.set_style(gtk::pango::Style::Italic)
            }
            layout.set_font_description(Some(&fd));
            layout.set_text(txt);
            layout.set_width(-1);
            let (tw, th) = layout.pixel_size();
            let tx = match align {
                1 => x + (w - tw as f64) / 2.,
                2 => x + w - tw as f64 - 6.,
                _ => x + 6.,
            }
            .max(x + 3.);
            let _ = cr.save();
            cr.rectangle(x + 2., y, w - 4., h - 1.);
            cr.clip();
            cr.move_to(tx.round(), (y + (h - th as f64) / 2.).round());
            pangocairo::functions::show_layout(cr, &layout);
            if under {
                rect(cr, tx, y + (h + th as f64) / 2. - 1., tw as f64, 1.)
            }
            let _ = cr.restore();
        };
        let merges = m.get_merged_cells(s).unwrap_or_default();
        let mut selected = None;
        for &(row, y, h) in &rows {
            let inrow = row >= a.row && row < a.row + a.height;
            color(cr, if inrow { sel } else { head });
            rect(cr, 0., y, X, h);
            color(cr, if inrow { accent } else { fg });
            print(
                &row.to_string(),
                0.,
                y,
                X,
                h,
                1,
                "Sans",
                12.,
                inrow,
                false,
                false,
            );
            for &(col, x, w) in &cols {
                let mut width = w;
                let mut height = h;
                let mut r = row;
                let mut c = col;
                if let Some(g) = merges.iter().find(|g| {
                    row >= g.row && row <= g.last_row() && col >= g.column && col <= g.last_column()
                }) {
                    if row != g.row.max(rows[0].0) || col != g.column.max(cols[0].0) {
                        continue;
                    }
                    r = g.row;
                    c = g.column;
                    width = cols
                        .iter()
                        .filter(|(i, _, _)| *i >= col && *i <= g.last_column())
                        .map(|v| v.2)
                        .sum();
                    height = rows
                        .iter()
                        .filter(|(i, _, _)| *i >= row && *i <= g.last_row())
                        .map(|v| v.2)
                        .sum();
                }
                let st = m
                    .get_model()
                    .get_style_for_cell(s, r, c)
                    .unwrap_or_default();
                let bg = ink(&m, &st.fill.color, paper);
                color(cr, &bg);
                rect(cr, x, y, width, height);
                if self.gridlines.get() {
                    color(cr, lines);
                    rect(cr, x + width - 1., y, 1., height);
                    rect(cr, x, y + height - 1., width, 1.);
                }
                if inrow
                    && col >= a.column
                    && col < a.column + a.width
                    && self.anchor.get() != (row, col)
                {
                    cr.set_source_rgba(0., 0.72, 0.5, 0.14);
                    rect(cr, x, y, width, height)
                }
                if self.anchor.get() == (r, c) {
                    selected = Some((x, y, width, height))
                }
                let t = value(&m, s, r, c);
                if t.is_empty() {
                    continue;
                }
                let f = &st.font;
                let mut fc = ink(&m, &f.color, fg);
                if dark && bg == paper && fc.eq_ignore_ascii_case("#000000") {
                    fc = fg.into()
                }
                color(cr, &fc);
                let align = match st.alignment.as_ref().map(|a| &a.horizontal) {
                    Some(Align::Right) => 2,
                    Some(Align::Center) => 1,
                    Some(Align::Left) => 0,
                    _ => {
                        if matches!(
                            m.get_model().get_cell_value_by_index(s, r, c),
                            Ok(CellValue::Number(_))
                        ) {
                            2
                        } else {
                            0
                        }
                    }
                };
                print(
                    &t,
                    x,
                    y,
                    width,
                    height,
                    align,
                    &f.name,
                    (f.sz as f64 * 1.3 * z).clamp(7., 120.),
                    f.b,
                    f.i,
                    f.u,
                );
            }
        }
        for &(c, x, w) in &cols {
            let on = c >= a.column && c < a.column + a.width;
            color(cr, if on { sel } else { head });
            rect(cr, x, 0., w, Y);
            color(cr, if on { accent } else { fg });
            print(&col(c), x, 0., w, Y, 1, "Sans", 12., on, false, false);
            color(cr, lines);
            rect(cr, x + w - 1., 0., 1., Y)
        }
        color(cr, head);
        rect(cr, 0., 0., X, Y);
        color(cr, lines);
        rect(cr, X - 1., 0., 1., self.grid.height() as f64);
        rect(cr, 0., Y - 1., self.grid.width() as f64, 1.);
        color(cr, accent);
        cr.set_line_width(2.);
        if let Some((x, y, w, h)) = selected {
            cr.rectangle(x + 1., y + 1., w - 2., h - 2.);
            let _ = cr.stroke();
        }
        if let (Some(left), Some(right), Some(top), Some(bottom)) = (
            cols.iter().find(|v| v.0 == a.column),
            cols.iter().find(|v| v.0 == a.column + a.width - 1),
            rows.iter().find(|v| v.0 == a.row),
            rows.iter().find(|v| v.0 == a.row + a.height - 1),
        ) && a.height + a.width > 2
        {
            cr.rectangle(
                left.1 + 1.,
                top.1 + 1.,
                right.1 + right.2 - left.1 - 2.,
                bottom.1 + bottom.2 - top.1 - 2.,
            );
            let _ = cr.stroke();
        }
    }
}
