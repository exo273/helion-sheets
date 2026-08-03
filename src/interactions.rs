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
