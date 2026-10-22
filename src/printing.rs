use super::*;
use records::Block;
const NAME: &str = "_xlnm.Print_Area";
fn defined(m: &Book, s: u32) -> Option<String> {
    m.get_defined_name_list()
        .into_iter()
        .find(|(name, i, _)| *i == Some(s) && name.eq_ignore_ascii_case(NAME))
        .map(|x| x.2)
}
