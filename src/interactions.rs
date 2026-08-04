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
