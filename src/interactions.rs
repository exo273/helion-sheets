use super::*;

#[derive(Default)]
pub(crate) enum Gesture {
    #[default]
    Idle,
    Select,
    Reference {
        start: Pos,
        end: Pos,
        before: String,
        after: String,
    },
    Fill(Option<Pos>),
    Resize {
        column: i32,
        left: f64,
        width: f64,
        initial: f64,
    },
}

fn bounds(a: &Area) -> (Pos, Pos) {
    (
        (a.row, a.column),
        (a.row + a.height - 1, a.column + a.width - 1),
    )
}
fn order(a: Pos, b: Pos) -> (Pos, Pos) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}
fn span(a: Pos, b: Pos) -> String {
    let ((r, c), (y, x)) = order(a, b);
    if a == b {
        addr(r, c)
    } else {
        format!("{}:{}", addr(r, c), addr(y, x))
    }
}
fn edge(axis: &Axis, n: i32) -> Option<(f64, f64)> {
    axis.iter().find(|v| v.0 == n).map(|v| (v.1, v.1 + v.2))
}
fn formula_parts(e: &Entry) -> Option<(String, String)> {
    let t = e.text();
    if !t.starts_with('=') {
        return None;
    }
    let (a, b) = e.selection_bounds().unwrap_or((e.position(), e.position()));
    let left: String = t.chars().take(a.min(b) as usize).collect();
    let right: String = t.chars().skip(a.max(b) as usize).collect();
    let prev = left.trim_end().chars().last()?;
    if left.matches('"').count() % 2 != 0 || (a == b && !"=+-*/^(;:&<>".contains(prev)) {
        return None;
    }
    Some((left, right))
}
impl Ui {
    fn editor(&self) -> &Entry {
        if gtk::prelude::WidgetExt::is_visible(&self.inline)
            && !gtk::prelude::GtkWindowExt::focus(&self.win)
                .is_some_and(|w| w.is_ancestor(&self.fx))
        {
            &self.inline
        } else {
            &self.fx
        }
    }
    pub(crate) fn place_editor(&self) {
        if !gtk::prelude::WidgetExt::is_visible(&self.inline) {
            return;
        }
        let (cols, rows) = self.axes();
        let (r, c) = self.anchor.get();
        let (Some((x, right)), Some((y, bottom))) = (edge(&cols, c), edge(&rows, r)) else {
            self.fx.grab_focus_without_selecting();
            self.fx.set_position(self.inline.position());
            self.inline.set_visible(false);
            return;
        };
        self.inline.set_margin_start(x as i32);
        self.inline.set_margin_top(y as i32);
        let w = (right - x)
            .max(24.)
            .min((self.grid.width() as f64 - x).max(24.));
        self.inline.set_size_request(w as i32, (bottom - y) as i32);
    }
    fn corner(&self, cols: &Axis, rows: &Axis) -> Option<(f64, f64)> {
        if self.editing.get() {
            return None;
        }
        let (r, c) = bounds(&self.area()).1;
        if self
            .book
            .borrow()
            .get_merged_cells(self.sheet.get())
            .ok()?
            .iter()
            .any(|g| r >= g.row && r <= g.last_row() && c >= g.column && c <= g.last_column())
        {
            return None;
        }
        Some((edge(cols, c)?.1, edge(rows, r)?.1))
    }
}
