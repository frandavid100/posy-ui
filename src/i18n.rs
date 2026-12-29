//! Traducción. Los textos van en inglés en el código y cada idioma en un archivo `po/`, que se
//! incluye en el programa. Sirve para los de la app y para los propios de la biblioteca.
use std::{collections::HashMap, path::Path, sync::OnceLock};

static OWN: Catalog = Catalog::new(&[("es", include_str!("../po/es.po"))]);

pub(crate) fn text(id: &'static str) -> &'static str {
    OWN.text(id)
}

/// Los idiomas de una app: el código de cada uno y su archivo PO.
pub struct Catalog {
    files: &'static [(&'static str, &'static str)],
    current: OnceLock<HashMap<String, String>>,
}

impl Catalog {
    pub const fn new(files: &'static [(&'static str, &'static str)]) -> Self {
        Self { files, current: OnceLock::new() }
    }

    /// El texto en el idioma del sistema, o tal cual si no está traducido.
    pub fn text<'a>(&'static self, id: &'a str) -> &'a str {
        let current = self.current.get_or_init(|| {
            let wanted = gtk::glib::language_names();
            choose(wanted.iter().map(|name| name.as_str()), self.files).map(parse).unwrap_or_default()
        });
        current.get(id).map_or(id, String::as_str)
    }

    /// Los textos de `call!("…")` o `call("…")` en los archivos de `sources` que faltan en ese
    /// idioma. Es para las pruebas de la app.
    pub fn untranslated(&self, language: &str, sources: impl AsRef<Path>, call: &str) -> Vec<String> {
        let po = self.files.iter().find(|(code, _)| *code == language).map(|(_, po)| parse(po)).unwrap_or_default();
        let mut missing = Vec::new();
        let mut folders = vec![sources.as_ref().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())) {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    missing.extend(calls(&std::fs::read_to_string(path).unwrap(), call).into_iter().filter(|text| !po.contains_key(text)));
                }
            }
        }
        missing.sort();
        missing.dedup();
        missing
    }
}

/// El primer idioma pedido que se puede dar. El inglés no necesita archivo.
fn choose<'a>(wanted: impl Iterator<Item = &'a str>, files: &[(&str, &'static str)]) -> Option<&'static str> {
    for name in wanted {
        if let Some((_, po)) = files.iter().find(|(code, _)| *code == name) {
            return Some(po);
        }
        if name == "en" || name == "C" {
            return None;
        }
    }
    None
}

/// Las parejas de un archivo PO. No usa las marcadas como dudosas, como hace gettext.
fn parse(po: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let (mut id, mut value, mut in_value, mut fuzzy) = (String::new(), String::new(), false, false);
    for line in po.lines().chain([""]) {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("msgid ") {
            (id, in_value) = (unquote(rest), false);
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            (value, in_value) = (unquote(rest), true);
        } else if line.starts_with('"') {
            if in_value { &mut value } else { &mut id }.push_str(&unquote(line));
        } else if line.starts_with("#,") {
            fuzzy = line.contains("fuzzy");
        } else if line.is_empty() {
            let (id, value) = (std::mem::take(&mut id), std::mem::take(&mut value));
            if !fuzzy && !id.is_empty() && !value.is_empty() {
                out.insert(id, value);
            }
            fuzzy = false;
        }
    }
    out
}

/// El contenido de un texto entre comillas, hasta la que lo cierra.
fn unquote(quoted: &str) -> String {
    let mut out = String::new();
    let mut chars = quoted.trim_start().strip_prefix('"').unwrap_or_default().chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

fn calls(source: &str, call: &str) -> Vec<String> {
    let found = source.match_indices(call).filter_map(|(at, _)| {
        let whole = !source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let rest = &source[at + call.len()..];
        let rest = rest.strip_prefix('!').unwrap_or(rest).strip_prefix('(')?.trim_start();
        (whole && rest.starts_with('"')).then(|| unquote(rest))
    });
    found.collect()
}

/// Cambia cada `{nombre}` por su valor. Un valor no se vuelve a mirar: puede llevar llaves.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let found = after.split_once('}').and_then(|(name, after)| Some((values.iter().find(|(n, _)| *n == name)?.1, after)));
        match found {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_texts_are_translated() {
        assert_eq!(OWN.untranslated("es", concat!(env!("CARGO_MANIFEST_DIR"), "/src"), "text"), [""; 0]);
    }

    #[test]
    fn language_is_the_first_available() {
        let files = [("es", "español"), ("pt_BR", "brasileño")];
        let choose = |wanted: &[&str]| choose(wanted.iter().copied(), &files);
        assert_eq!(choose(&["es_ES.UTF-8", "es_ES", "es.UTF-8", "es", "C"]), Some("español"));
        assert_eq!(choose(&["pt_BR", "pt", "C"]), Some("brasileño"));
        assert_eq!(choose(&["ca", "es", "C"]), Some("español"));
        assert_eq!(choose(&["en_GB", "en", "es", "C"]), None, "prefiere el inglés");
        assert_eq!(choose(&["fr", "C"]), None);
    }

    #[test]
    fn po_files() {
        let po = parse(
            "msgid \"\"\nmsgstr \"cabecera\"\n\nmsgid \"\"\n\"a \"\n\"\\\"b\\\"\"\nmsgstr \"\"\n\"c\\n\"\n\"d\"\n\n#, fuzzy\nmsgid \"x\"\nmsgstr \"y\"\n\nmsgid \"z\"\nmsgstr \"\"\n",
        );
        assert_eq!(po, HashMap::from([("a \"b\"".to_string(), "c\nd".to_string())]));
    }

    #[test]
    fn calls_in_the_code() {
        assert_eq!(calls("t!(\"a\") format!(\"b\") t!(\n  \"c \\\"d\\\"\") t!(name)", "t"), ["a", "c \"d\""]);
    }
}
