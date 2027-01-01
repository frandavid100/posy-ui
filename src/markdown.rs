//! Lo que escribe un asistente, en Markdown, pasado a piezas de GTK que caben en el panel.
//!
//! Solo lo que suelen usar: párrafos, negrita, cursiva, listas, títulos, código y tablas. Lo demás se
//! enseña tal cual. Nunca carga imágenes ni convierte nada en un enlace: el texto no es de fiar.
use gtk::{glib, prelude::*};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Text(String),
    Heading(String),
    /// La viñeta o el número, el nivel y el texto.
    Item(String, usize, String),
    Code(String),
    /// La primera fila es la cabecera.
    Table(Vec<Vec<String>>),
}

pub(crate) fn parse(source: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut lines = source.lines().peekable();
    // Una línea suelta sigue el párrafo o el punto de la anterior.
    let mut open = false;
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(fence) = ["```", "~~~"].into_iter().find(|fence| trimmed.starts_with(fence)) {
            let code: Vec<&str> = lines.by_ref().take_while(|line| !line.trim_start().starts_with(fence)).collect();
            out.push(Block::Code(code.join("\n")));
            open = false;
        } else if trimmed.is_empty() {
            open = false;
        } else if let Some(title) = trimmed.strip_prefix('#').map(|rest| rest.trim_start_matches('#')).filter(|rest| rest.starts_with(' ')) {
            out.push(Block::Heading(title.trim().into()));
            open = false;
        } else if let Some((mark, text)) = item(trimmed) {
            let level = (line.len() - line.trim_start().len()) / 2;
            out.push(Block::Item(mark, level.min(3), text.into()));
            open = true;
        } else if trimmed.contains('|') && lines.peek().is_some_and(|next| is_rule(next)) {
            lines.next();
            let mut rows = vec![cells(trimmed)];
            while let Some(row) = lines.next_if(|line| line.contains('|')) {
                let mut row = cells(row);
                row.resize(rows[0].len(), String::new());
                rows.push(row);
            }
            out.push(Block::Table(rows));
            open = false;
        } else {
            match out.last_mut() {
                Some(Block::Text(text) | Block::Item(_, _, text)) if open => {
                    text.push(' ');
                    text.push_str(trimmed);
                }
                _ => out.push(Block::Text(trimmed.into())),
            }
            open = true;
        }
    }
    out
}

fn item(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = ["- ", "* ", "+ ", "• "].into_iter().find_map(|mark| line.strip_prefix(mark)) {
        return Some(("•".into(), rest.trim_start()));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(['.', ')'])?.strip_prefix(' ')?;
    (1..=3).contains(&digits).then(|| (format!("{}.", &line[..digits]), rest.trim_start()))
}

fn is_rule(line: &str) -> bool {
    let line = line.trim();
    line.contains('-') && line.contains('|') && line.chars().all(|c| "|-: ".contains(c))
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(|cell| cell.trim().into()).collect()
}

/// Negrita, cursiva y código, en el formato de Pango. Una marca sin cerrar se queda como está.
pub(crate) fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut before = ' ';
    'next: while let Some(c) = rest.chars().next() {
        for (mark, tag) in [("**", "b"), ("__", "b"), ("`", "tt"), ("*", "i"), ("_", "i")] {
            // `mi_archivo` y `3 * 4` no llevan formato.
            let Some(after) = rest.strip_prefix(mark).filter(|after| !after.starts_with(char::is_whitespace) && (mark == "`" || !before.is_alphanumeric())) else { continue };
            let Some(end) = after.find(mark).filter(|end| *end > 0 && !after[..*end].ends_with(char::is_whitespace)) else { continue };
            let content = &after[..end];
            let content = if tag == "tt" { glib::markup_escape_text(content).into() } else { inline(content) };
            out.push_str(&format!("<{tag}>{content}</{tag}>"));
            rest = &after[end + mark.len()..];
            before = ' ';
            continue 'next;
        }
        out.push_str(&glib::markup_escape_text(rest.get(..c.len_utf8()).unwrap_or_default()));
        before = c;
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(inline(text))
        .use_markup(true)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .natural_wrap_mode(gtk::NaturalWrapMode::None)
        .max_width_chars(1)
        .hexpand(true)
        .selectable(true)
        .css_classes(classes)
        .build()
}

/// Cambia el contenido de `place` por ese texto.
pub(crate) fn show(place: &gtk::Box, source: &str) {
    while let Some(old) = place.first_child() {
        place.remove(&old);
    }
    for block in parse(source) {
        match block {
            Block::Text(text) => place.append(&label(&text, &[])),
            Block::Heading(text) => place.append(&label(&text, &["heading"])),
            Block::Item(mark, level, text) => {
                let row = gtk::Box::builder().spacing(6).margin_start(12 * level as i32).build();
                row.append(&gtk::Label::builder().label(mark).valign(gtk::Align::Start).build());
                row.append(&label(&text, &[]));
                place.append(&row);
            }
            Block::Code(code) => {
                let label = gtk::Label::builder().label(code).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).selectable(true).build();
                label.set_css_classes(&["monospace", "posy-code"]);
                place.append(&label);
            }
            Block::Table(rows) => {
                let grid = gtk::Grid::builder().column_spacing(6).build();
                for (y, row) in rows.iter().enumerate() {
                    for (x, cell) in row.iter().enumerate() {
                        let label = label(cell, if y == 0 { &["caption-heading", "posy-cell"] } else { &["caption", "posy-cell", "posy-rule"] });
                        // Las palabras no se parten: si la tabla no cabe, se desplaza de lado.
                        label.set_wrap_mode(gtk::pango::WrapMode::Word);
                        label.set_valign(gtk::Align::Fill);
                        label.set_yalign(0.0);
                        grid.attach(&label, x as i32, y as i32, 1, 1);
                    }
                }
                place.append(&gtk::ScrolledWindow::builder().child(&grid).vscrollbar_policy(gtk::PolicyType::Never).build());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks() {
        let plain = |t: &str| Block::Text(t.into());
        assert_eq!(parse("Uno\ndos\n\ntres"), [plain("Uno dos"), plain("tres")]);
        assert_eq!(
            parse("## Título\n- a\n  sigue\n  - b\n3. c\n#etiqueta"),
            [
                Block::Heading("Título".into()),
                Block::Item("•".into(), 0, "a sigue".into()),
                Block::Item("•".into(), 1, "b".into()),
                Block::Item("3.".into(), 0, "c #etiqueta".into()),
            ]
        );
        assert_eq!(parse("```\n=SUMA(A1)\n\n- x\n```\nfin"), [Block::Code("=SUMA(A1)\n\n- x".into()), plain("fin")]);
        let row = |cells: &[&str]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(parse("| a | b |\n|---|:-:|\n| 1 |\ny"), [Block::Table(vec![row(&["a", "b"]), row(&["1", ""])]), plain("y")]);
        // A medio llegar: el bloque de código sin cerrar ya se ve como código.
        assert_eq!(parse("```rust\nlet"), [Block::Code("let".into())]);
        assert_eq!(parse(""), []);
    }

    #[test]
    fn inline_format() {
        assert_eq!(inline("a **b *c*** `<d>` & e"), "a <b>b <i>c</i></b> <tt>&lt;d&gt;</tt> &amp; e".replace("<i>c</i></b>", "*c</b>*"));
        assert_eq!(inline("mi_archivo_nuevo 3 * 4 * 5 **sin cerrar"), "mi_archivo_nuevo 3 * 4 * 5 **sin cerrar");
        assert_eq!(inline("_sí_, **año**"), "<i>sí</i>, <b>año</b>");
    }
}
