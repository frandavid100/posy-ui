//! La ventana de atajos de GNOME, con su buscador: el diálogo de libadwaita 1.8 o, si el sistema
//! es anterior, la ventana de GTK.
use adw::prelude::*;
use gtk::glib;

use crate::{i18n::text, keys};

/// Enseña los atajos por grupos. Cada uno lleva su nombre y sus teclas, como `"<Control>s"`; si
/// tiene varias, separadas por espacios. En Mac salen las suyas, con Cmd. A los nombres se les quitan los puntos suspensivos.
pub fn show<T: AsRef<str>, R: AsRef<[(T, &'static str)]>>(parent: &impl IsA<gtk::Window>, groups: &[(T, R)]) {
    let modern = adw::minor_version() >= 8;
    let builder = gtk::Builder::new();
    builder.add_from_string(&describe(groups, modern)).expect("los atajos forman una ventana correcta");
    if let Some(dialog) = builder.object::<adw::Dialog>("shortcuts") {
        dialog.set_title(text("Keyboard Shortcuts"));
        dialog.present(Some(parent.upcast_ref::<gtk::Window>()));
    } else if let Some(window) = builder.object::<gtk::Window>("shortcuts") {
        window.set_transient_for(Some(parent));
        window.present();
    }
}

fn describe<T: AsRef<str>, R: AsRef<[(T, &'static str)]>>(groups: &[(T, R)], modern: bool) -> String {
    let (group, item) = if modern { ("AdwShortcutsSection", "AdwShortcutsItem") } else { ("GtkShortcutsGroup", "GtkShortcutsShortcut") };
    let escape = |text: &str| glib::markup_escape_text(text.trim_end_matches('…'));
    let property = |name: &str, value: &str| format!(r#"<property name="{name}">{}</property>"#, escape(value));
    let mut body = String::new();
    for (title, items) in groups {
        body += &format!(r#"<child><object class="{group}">{}"#, property("title", title.as_ref()));
        for (title, accelerators) in items.as_ref() {
            let (title, keys) = (property("title", title.as_ref()), property("accelerator", &keys::accel(accelerators)));
            body += &format!(r#"<child><object class="{item}">{title}{keys}</object></child>"#);
        }
        body += "</object></child>";
    }
    if modern {
        return format!(r#"<interface><object class="AdwShortcutsDialog" id="shortcuts">{body}</object></interface>"#);
    }
    let section = format!("{}{}", property("section-name", "all"), property("max-height", "14"));
    format!(
        r#"<interface><object class="GtkShortcutsWindow" id="shortcuts"><property name="modal">true</property><child><object class="GtkShortcutsSection">{section}{body}</object></child></object></interface>"#
    )
}
