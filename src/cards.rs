//! Las tarjetas de Revisión: un comentario, un cambio o una conversación, con el mismo aspecto.
use gtk::{glib, prelude::*};

use crate::style;

/// Lo que dice una tarjeta. Lo vacío no ocupa sitio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card<'a> {
    pub icon: &'a str,
    /// Qué es, para quien no ve el icono: «Comentario».
    pub kind: &'a str,
    /// Casi siempre, el autor.
    pub title: &'a str,
    pub text: &'a str,
    /// En gris, una línea cada uno: a qué va unido, cuántas respuestas tiene.
    pub details: &'a [&'a str],
}

/// La tarjeta y el botón que la ocupa entera: pulsarla la abre o lleva al sitio.
pub fn card(what: &Card) -> (gtk::Box, gtk::Button) {
    style::install();
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-proposal"]).build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    if !what.icon.is_empty() {
        let icon = gtk::Image::builder().icon_name(what.icon).valign(gtk::Align::Start).margin_top(2).build();
        icon.set_tooltip_text(Some(what.kind).filter(|kind| !kind.is_empty()));
        head.append(&icon);
    }
    head.append(&words(what.title, &["heading"], 2));
    body.append(&head);
    if !what.text.is_empty() {
        body.append(&words(what.text, &[], 4));
    }
    for detail in what.details.iter().filter(|detail| !detail.is_empty()) {
        body.append(&words(detail, &["dim-label"], 1));
    }
    let go = gtk::Button::builder().child(&body).css_classes(["flat", "posy-go"]).build();
    let said: Vec<&str> = [what.kind, what.title, what.text].into_iter().chain(what.details.iter().copied()).filter(|part| !part.is_empty()).collect();
    go.update_property(&[gtk::accessible::Property::Label(&said.join(". "))]);
    card.append(&go);
    (card, go)
}

/// Lo que se puede hacer con ella, una opción debajo de otra: en el ancho del panel no caben en fila en
/// todos los idiomas. La primera va resaltada.
pub fn options(card: &gtk::Box, names: &[&str]) -> Vec<gtk::Button> {
    let line = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-options"]).build();
    let buttons = names.iter().enumerate().map(|(i, name)| {
        let label = gtk::Label::builder().label(*name).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).hexpand(true).build();
        let button = gtk::Button::builder().child(&label).css_classes(["flat", if i == 0 { "suggested" } else { "plain" }]).build();
        line.append(&button);
        button
    });
    let buttons: Vec<_> = buttons.collect();
    card.append(&line);
    buttons
}

/// «Ayer», «hace 2 h»: cuándo fue, en pocas letras. `None` si la fecha no se entiende.
pub fn ago(date: &glib::DateTime) -> Option<String> {
    use crate::i18n::{fill, text};
    let (now, date) = (glib::DateTime::now_local().ok()?, date.to_local().ok()?);
    let seconds = (now.to_unix() - date.to_unix()).max(0);
    let days = i64::from(now.ymd() != date.ymd()) * (seconds / 86400).max(1);
    let count = |message: &'static str, n: i64| fill(text(message), &[("n", &n.to_string())]);
    Some(match days {
        0 if seconds < 60 => text("now").into(),
        0 if seconds < 3600 => count("{n} min ago", seconds / 60),
        0 => count("{n} h ago", seconds / 3600),
        1 => text("yesterday").into(),
        2..=6 => count("{n} days ago", days),
        _ => date.format("%x").ok()?.into(),
    })
}

fn words(value: &str, classes: &[&str], lines: i32) -> gtk::Label {
    gtk::Label::builder()
        .label(value)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .max_width_chars(1)
        .hexpand(true)
        .lines(lines)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(classes)
        .build()
}
