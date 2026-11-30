use super::*;
use std::{collections::HashMap, sync::OnceLock};
pub const LANGUAGES: [(&str, &str); 14] = [
    ("es", "Español"),
    ("en", "English"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("sv", "Svenska"),
    ("cs", "Čeština"),
    ("ro", "Română"),
    ("el", "Ελληνικά"),
    ("uk", "Українська"),
    ("ru", "Русский"),
];

fn path() -> PathBuf {
    glib::user_config_dir().join("helion-sheets/language")
}
type Catalog = HashMap<String, String>;
fn catalog(code: &str) -> Catalog {
    let src = match code {
        "en" => include_str!("../locales/en.json"),
        "fr" => include_str!("../locales/fr.json"),
        "de" => include_str!("../locales/de.json"),
        "it" => include_str!("../locales/it.json"),
        "pt" => include_str!("../locales/pt.json"),
        "nl" => include_str!("../locales/nl.json"),
        "pl" => include_str!("../locales/pl.json"),
        "sv" => include_str!("../locales/sv.json"),
        "cs" => include_str!("../locales/cs.json"),
        "ro" => include_str!("../locales/ro.json"),
        "el" => include_str!("../locales/el.json"),
        "uk" => include_str!("../locales/uk.json"),
        "ru" => include_str!("../locales/ru.json"),

        _ => return Catalog::new(),
    };
    serde_json::from_str(src).expect("embedded catalog")
}
pub fn tr(s: &str) -> &str {
    static M: OnceLock<Catalog> = OnceLock::new();
    M.get_or_init(|| catalog(fs::read_to_string(path()).unwrap_or_default().trim()))
        .get(s)
        .map_or(s, String::as_str)
}
