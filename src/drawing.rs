// Native DrawingML charts. Keep the visual finish in a private extension,
// while the editable series, labels and placement use Excel's own elements.
use super::*;
use charts::{COLORS, Chart};
use roxmltree::Document;
use std::collections::BTreeMap;
use validation::xml;
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DRAW: &str = "http://schemas.openxmlformats.org/drawingml/2006";
const EXTRA: &str = "urn:helion:sheets:chart:v1";
