//! Las tarjetas de Revisión.
use gtk::prelude::*;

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
