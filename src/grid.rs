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
