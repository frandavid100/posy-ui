//! Un botón discreto en la cabecera de un documento con partes que no se conservan al guardar. Avisa
//! nada más abrirlo; [`crate::dialogs::ask_losses`] pregunta después, al guardar encima.
use gtk::prelude::*;

use crate::i18n::text;

/// Alto de la lista antes de desplazarse.
const LIST_HEIGHT: i32 = 240;

pub struct LossesButton {
    pub root: gtk::MenuButton,
    reason: gtk::Label,
    parts: gtk::Label,
    list: gtk::ScrolledWindow,
}

impl LossesButton {
    /// `save_copy` es la acción de guardar con otro nombre.
    pub fn new(save_copy: &str) -> Self {
        let title = text("Unsupported Parts");
        let label = |class: &str| gtk::Label::builder().xalign(0.0).wrap(true).max_width_chars(34).css_classes([class]).build();
        let (heading, reason, parts, hint) = (label("heading"), label("body"), label("body"), label("dim-label"));
        heading.set_label(title);
        hint.set_label(text("Save a copy to keep the original as it is."));
        let list = gtk::ScrolledWindow::builder()
            .child(&parts)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .propagate_natural_width(true)
            .max_content_height(LIST_HEIGHT)
            .build();
        let copy = gtk::Button::builder().label(text("Save a Copy…")).build();
        copy.set_detailed_action_name(save_copy);
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
        content.append(&heading);
        content.append(&reason);
        content.append(&list);
        content.append(&hint);
        content.append(&copy);
        let popover = gtk::Popover::builder().child(&content).build();
        let weak = popover.downgrade();
        copy.connect_clicked(move |_| {
            if let Some(popover) = weak.upgrade() {
                popover.popdown();
            }
        });
        let root = gtk::MenuButton::builder().icon_name("dialog-warning-symbolic").tooltip_text(title).popover(&popover).visible(false).build();
        root.update_property(&[gtk::accessible::Property::Label(title)]);
        Self { root, reason, parts, list }
    }

    /// Enseña el botón. `reason` dice qué pasa con esas partes, ya traducido.
    pub fn show(&self, reason: &str, parts: &[String]) {
        self.reason.set_label(reason);
        self.parts.set_label(&parts.iter().map(|part| format!("• {part}")).collect::<Vec<_>>().join("\n"));
        self.list.set_visible(!parts.is_empty());
        self.root.set_visible(true);
    }

    /// Lo quita, por ejemplo después de guardar: el archivo ya es lo que la app ha escrito.
    pub fn hide(&self) {
        self.root.popdown();
        self.root.set_visible(false);
    }
}
