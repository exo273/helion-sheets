//! Static inspection only. No VBA runtime, COM bridge or evaluation of source.
use super::*;
use std::io::{Cursor, Read, Seek};

const LIMIT_BYTES: u64 = 8 * 1024 * 1024;
#[derive(Clone)]
pub struct Module {
    name: String,
    source: String,
}
pub type Project = Res<std::sync::Arc<[Module]>>;
fn limited(r: impl Read) -> Res<Vec<u8>> {
    let mut b = Vec::new();
    r.take(LIMIT_BYTES + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT_BYTES {
        return Err("El módulo o proyecto supera 8 MiB.".into());
    }
    Ok(b)
}
fn project(bytes: Vec<u8>) -> Project {
    let p = calamine::vba::VbaProject::new(&mut Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut names = p.get_module_names();
    names.sort_unstable();
    let mut remaining = LIMIT_BYTES as usize;
    let mut modules = Vec::new();
    for name in names {
        let source = p.get_module(name).map_err(|e| e.to_string())?;
        remaining = remaining
            .checked_sub(source.len())
            .ok_or("El código supera 8 MiB.")?;
        modules.push(Module {
            name: name.into(),
            source: source.replace("\r\n", "\n"),
        });
    }
    modules.sort_by_key(|m| {
        !m.source
            .lines()
            .any(|l| l.to_ascii_lowercase().contains("sub "))
    });
    Ok(modules.into())
}
pub fn embedded<R: Read + Seek>(zip: &mut zip::ZipArchive<R>) -> Option<Project> {
    let index = zip
        .file_names()
        .position(|n| n.is_ok_and(|v| v.eq_ignore_ascii_case("xl/vbaProject.bin")))?;
    Some(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let file = zip.by_index(index).map_err(|e| e.to_string())?;
            project(limited(file)?)
        }))
        .unwrap_or_else(|_| Err("Proyecto VBA ilegible".into())),
    )
}

#[test]
fn external_fixture() {
    let Ok(path) = std::env::var("SHEETS_XLSM_FIXTURE") else {
        return;
    };
    let data = fs::read(path).unwrap();
    let book = decode(&data).unwrap();
    let modules = book.macros.as_ref().unwrap().as_ref().unwrap();
    assert!(modules.iter().any(|m| !m.source.is_empty()));
    println!(
        "{:?}",
        modules
            .iter()
            .map(|m| (&m.name, m.source.len()))
            .collect::<Vec<_>>()
    );
    assert!(decode(&encode(&book).unwrap()).unwrap().macros.is_none());
}

mod translate;
fn text_module(bytes: &[u8]) -> Res<String> {
    use encoding_rs::{Encoding, WINDOWS_1252};
    let text = if let Some((encoding, skip)) = Encoding::for_bom(bytes) {
        encoding
            .decode_without_bom_handling_and_without_replacement(&bytes[skip..])
            .ok_or("Texto dañado")?
            .into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.into()
    } else {
        WINDOWS_1252.decode(bytes).0.into_owned()
    };
    if text.contains('\0') {
        return Err("Se esperaba un archivo de texto.".into());
    }
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}
fn load(path: PathBuf) -> Project {
    let file = fs::File::open(&path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "xlsm" | "xlam" | "xlsb" | "xltm" => {
            embedded(&mut zip::ZipArchive::new(file).map_err(|e| e.to_string())?)
                .ok_or_else(|| "No se encontró un proyecto VBA.".to_owned())?
        }
        "bas" | "cls" | "vbs" => Ok(vec![Module {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            source: text_module(&limited(file)?)?,
        }]
        .into()),
        _ => Err("Formato no admitido".into()),
    }
}

fn panel(row: &Row, name: &str) -> gtk::TextView {
    let box_ = Row::new(Vertical, 8);
    let header = Row::new(Horizontal, 8);
    let title = Label::new(Some(name));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_xalign(0.);
    header.append(&title);
    let view = gtk::TextView::builder()
        .editable(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(12)
        .right_margin(12)
        .top_margin(12)
        .bottom_margin(12)
        .pixels_below_lines(4)
        .build();
    let copy = Button::from_icon_name("edit-copy-symbolic");
    copy.add_css_class("flat");
    copy.set_tooltip_text(Some(tr("Copiar")));
    let buf = view.buffer();
    copy.connect_clicked(move |b| {
        b.clipboard()
            .set_text(&buf.text(&buf.start_iter(), &buf.end_iter(), false))
    });
    header.append(&copy);
    box_.append(&header);
    box_.append(
        &gtk::ScrolledWindow::builder()
            .child(&view)
            .has_frame(true)
            .hexpand(true)
            .vexpand(true)
            .build(),
    );
    row.append(&box_);
    view
}
