//! Las preguntas al cerrar y guardar, las contraseñas y los avisos cuando algo no sale bien.
use adw::prelude::*;

use crate::{
    i18n::{fill, text},
    style,
};

/// Un archivo con cambios sin guardar.
#[derive(Clone, Debug)]
pub struct Unsaved {
    pub name: String,
    /// Dónde está, o `None` si todavía no se ha guardado nunca.
    pub place: Option<String>,
}

/// Qué hacer con los cambios sin guardar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changes {
    /// Dejarlo todo abierto.
    Cancel,
    Discard,
    Save,
}

/// Qué hacer si al guardar se pierde contenido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Losses {
    Cancel,
    /// Guardar con otro nombre, sin tocar el original.
    Copy,
    Overwrite,
}

/// Qué hacer con la contraseña de un archivo.
#[derive(Clone, PartialEq, Eq)]
pub enum Protection {
    /// Dejarla como está.
    Cancel,
    /// Quitarla.
    Remove,
    /// Ponerla o cambiarla por esta.
    Set(String),
}

/// No enseña la contraseña, para que no acabe en un registro.
impl std::fmt::Debug for Protection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cancel => "Cancel",
            Self::Remove => "Remove",
            Self::Set(_) => "Set(…)",
        })
    }
}

/// Lo más alto que puede ser una lista dentro de un diálogo; después se desplaza.
const LIST_HEIGHT: i32 = 320;

/// Pregunta por los cambios de un archivo antes de cerrarlo.
pub async fn ask_save(parent: &impl IsA<gtk::Widget>, name: &str) -> Changes {
    let title = fill(text("Save Changes to “{name}”?"), &[("name", name)]);
    let dialog = adw::AlertDialog::new(Some(&title), Some(text("If you continue without saving, your changes will be lost.")));
    dialog.add_responses(&[("cancel", text("Cancel")), ("discard", text("Discard")), ("save", text("Save"))]);
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    match ask(&dialog, parent, "save").await.as_str() {
        "save" => Changes::Save,
        "discard" => Changes::Discard,
        _ => Changes::Cancel,
    }
}

/// Pregunta por los cambios de varios archivos al cerrar la ventana. Devuelve cuáles hay que
/// guardar, en el mismo orden, o `None` para dejarlo todo abierto. Los demás se descartan.
pub async fn ask_save_all(parent: &impl IsA<gtk::Widget>, files: &[Unsaved]) -> Option<Vec<bool>> {
    if let [file] = files {
        return match ask_save(parent, &file.name).await {
            Changes::Cancel => None,
            answer => Some(vec![answer == Changes::Save]),
        };
    }
    if files.is_empty() {
        return Some(vec![]);
    }
    let dialog = adw::AlertDialog::new(Some(text("Save Changes?")), Some(text("Select the files to save. Changes in unchecked files will be discarded.")));
    dialog.add_responses(&[("cancel", text("Cancel")), ("discard", text("Discard All")), ("save", text("Save"))]);
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);

    let list = list();
    let checks: Vec<_> = names(files)
        .iter()
        .zip(files)
        .map(|(name, file)| {
            let check = gtk::CheckButton::builder().active(true).valign(gtk::Align::Center).build();
            check.update_property(&[gtk::accessible::Property::Label(name)]);
            let place = file.place.as_deref().unwrap_or(text("Not saved to a file"));
            let row = style::plain_row(name, place);
            row.set_activatable_widget(Some(&check));
            row.add_prefix(&check);
            list.append(&row);
            check
        })
        .collect();
    for check in &checks {
        let (dialog, all) = (dialog.downgrade(), checks.iter().map(|c| c.downgrade()).collect::<Vec<_>>());
        check.connect_toggled(move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.set_response_enabled("save", all.iter().any(|c| c.upgrade().is_some_and(|c| c.is_active())));
            }
        });
    }
    dialog.set_extra_child(Some(&scrolled_list(&list, LIST_HEIGHT)));
    // Sitio para los nombres y las carpetas. Hay que preguntar: existe desde libadwaita 1.6.
    if dialog.find_property("prefer-wide-layout").is_some() {
        dialog.set_property("prefer-wide-layout", true);
    }
    match ask(&dialog, parent, "save").await.as_str() {
        "save" => Some(checks.iter().map(|c| c.is_active()).collect()),
        "discard" => Some(vec![false; files.len()]),
        _ => None,
    }
}

/// Avisa de que no se ha podido guardar. `true` si hay que elegir otro sitio.
pub async fn save_failed(parent: &impl IsA<gtk::Widget>, name: &str, detail: &str) -> bool {
    let dialog = adw::AlertDialog::new(Some(&fill(text("“{name}” Was Not Saved"), &[("name", name)])), Some(detail));
    dialog.add_responses(&[("cancel", text("Cancel")), ("elsewhere", text("Save Elsewhere…"))]);
    ask(&dialog, parent, "elsewhere").await == "elsewhere"
}

/// Avisa de que no se ha podido abrir un archivo.
pub async fn open_failed(parent: &impl IsA<gtk::Widget>, name: &str, detail: &str) {
    let dialog = adw::AlertDialog::new(Some(&fill(text("Could Not Open “{name}”"), &[("name", name)])), Some(detail));
    dialog.add_response("cancel", text("Close"));
    dialog.set_close_response("cancel");
    dialog.choose_future(Some(parent)).await;
}

/// Avisa, antes de guardar, de lo que se perdería. `reason` explica por qué, ya traducido, y
/// `parts` dice qué, si se sabe; vacío, el título solo dice que podría perderse algo.
/// Con `overwrite` se puede guardar encima del original.
pub async fn ask_losses(parent: &impl IsA<gtk::Widget>, reason: &str, parts: &[String], overwrite: bool) -> Losses {
    let body = format!("{reason} {}", text("Save a copy to keep the original as it is."));
    let title = if parts.is_empty() { text("Some Content Could Be Lost") } else { text("Some Content Would Be Lost") };
    let dialog = adw::AlertDialog::new(Some(title), Some(&body));
    dialog.add_response("cancel", text("Cancel"));
    if overwrite {
        dialog.add_response("overwrite", text("Save Anyway"));
        dialog.set_response_appearance("overwrite", adw::ResponseAppearance::Destructive);
    }
    dialog.add_response("copy", text("Save a Copy…"));
    if !parts.is_empty() {
        let list = list();
        parts.iter().for_each(|part| list.append(&style::plain_row(part, "")));
        dialog.set_extra_child(Some(&scrolled_list(&list, LIST_HEIGHT)));
    }
    match ask(&dialog, parent, "copy").await.as_str() {
        "copy" => Losses::Copy,
        "overwrite" => Losses::Overwrite,
        _ => Losses::Cancel,
    }
}

/// Pregunta al guardar si otro programa ha cambiado el archivo desde que se abrió. Lo usa
/// [`crate::FileWatch::before_saving`].
pub async fn ask_changed(parent: &impl IsA<gtk::Widget>, name: &str) -> Losses {
    let body = text("Another program has changed the file since you opened it. If you overwrite it, those changes will be lost. Save a copy to keep both versions.");
    ask_copy(parent, &fill(text("Overwrite “{name}”?"), &[("name", name)]), body, text("Overwrite")).await
}

/// Pregunta antes de recargar un documento con cambios sin guardar. `Overwrite` es descartarlos.
pub(crate) async fn ask_reload(parent: &impl IsA<gtk::Widget>, name: &str) -> Losses {
    let body = text("The changes you have not saved will be lost. Save a copy to keep them.");
    ask_copy(parent, &fill(text("Reload “{name}”?"), &[("name", name)]), body, text("Discard and Reload")).await
}

async fn ask_copy(parent: &impl IsA<gtk::Widget>, title: &str, body: &str, overwrite: &str) -> Losses {
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    dialog.add_responses(&[("cancel", text("Cancel")), ("overwrite", overwrite), ("copy", text("Save a Copy…"))]);
    dialog.set_response_appearance("overwrite", adw::ResponseAppearance::Destructive);
    match ask(&dialog, parent, "copy").await.as_str() {
        "copy" => Losses::Copy,
        "overwrite" => Losses::Overwrite,
        _ => Losses::Cancel,
    }
}

/// Pide la contraseña de un archivo para abrirlo; `None` si se cancela. Con `wrong`, la anterior no
/// era la buena.
pub async fn ask_password(parent: &impl IsA<gtk::Widget>, name: &str, wrong: bool) -> Option<String> {
    let body = if wrong { text("That is not the password of “{name}”. Try again.") } else { text("“{name}” is protected.") };
    let dialog = adw::AlertDialog::new(Some(text("Password Required")), Some(&fill(body, &[("name", name)])));
    dialog.add_responses(&[("cancel", text("Cancel")), ("open", text("Open"))]);
    let password = password_entry(text("Password"));
    dialog.set_extra_child(Some(&password));
    dialog.set_focus(Some(&password));
    (ask(&dialog, parent, "open").await == "open").then(|| password.text().into())
}

/// Pone una contraseña a un archivo, escrita dos veces; si ya tiene una (`protected`), también la
/// quita. `note` es lo que la app quiera añadir, ya traducido, o nada.
pub async fn ask_protection(parent: &impl IsA<gtk::Widget>, protected: bool, note: &str) -> Protection {
    let body = text("The file is encrypted the next time it is saved. Without the password nobody can open it, not even you.");
    let dialog = adw::AlertDialog::new(Some(text("Protect with a Password")), Some(format!("{body} {note}").trim_end()));
    dialog.add_response("cancel", text("Cancel"));
    if protected {
        dialog.add_response("remove", text("Remove Password"));
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    }
    dialog.add_response("protect", text("Protect"));
    dialog.set_response_enabled("protect", false);
    let (first, second) = (password_entry(text("Password")), password_entry(text("Repeat Password")));
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
    fields.append(&first);
    fields.append(&second);
    dialog.set_extra_child(Some(&fields));
    dialog.set_focus(Some(&first));
    for entry in [&first, &second] {
        let (dialog, first, second) = (dialog.downgrade(), first.downgrade(), second.downgrade());
        entry.connect_changed(move |_| {
            let (Some(dialog), Some(first), Some(second)) = (dialog.upgrade(), first.upgrade(), second.upgrade()) else { return };
            let same = first.text() == second.text();
            dialog.set_response_enabled("protect", same && !first.text().is_empty());
            let wrong = !same && !second.text().is_empty();
            if wrong {
                second.add_css_class("error")
            } else {
                second.remove_css_class("error")
            }
            let state = if wrong { gtk::AccessibleInvalidState::True } else { gtk::AccessibleInvalidState::False };
            second.update_state(&[gtk::accessible::State::Invalid(state)]);
        });
    }
    match ask(&dialog, parent, "protect").await.as_str() {
        "protect" => Protection::Set(first.text().into()),
        "remove" => Protection::Remove,
        _ => Protection::Cancel,
    }
}

fn password_entry(label: &str) -> gtk::PasswordEntry {
    let entry = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).placeholder_text(label).build();
    entry.update_property(&[gtk::accessible::Property::Label(label)]);
    entry
}

/// Intro elige `best`, que va destacada; Escape cancela.
async fn ask(dialog: &adw::AlertDialog, parent: &impl IsA<gtk::Widget>, best: &str) -> gtk::glib::GString {
    dialog.set_response_appearance(best, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(best));
    dialog.set_close_response("cancel");
    dialog.clone().choose_future(Some(parent)).await
}

fn list() -> gtk::ListBox {
    gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build()
}

/// Una lista que se desplaza dentro de su marco cuando mide más que `height`. Va sin `boxed-list`: con
/// ella, el marco se desplaza con la lista y queda cortado, con las esquinas rectas.
pub fn scrolled_list(list: &gtk::ListBox, height: i32) -> gtk::ScrolledWindow {
    style::install();
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(height)
        .css_classes(["card", "posy-list"])
        .overflow(gtk::Overflow::Hidden)
        .child(list)
        .build()
}

/// Los que aún no están en ningún archivo se numeran si se llaman igual.
fn names(files: &[Unsaved]) -> Vec<String> {
    let same = |a: &Unsaved, b: &Unsaved| a.place.is_none() && b.place.is_none() && a.name == b.name;
    let number = |i: usize| files[..=i].iter().filter(|f| same(f, &files[i])).count();
    let repeated = |file: &Unsaved| files.iter().filter(|f| same(f, file)).count() > 1;
    files.iter().enumerate().map(|(i, file)| if repeated(file) { format!("{} ({})", file.name, number(i)) } else { file.name.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_names_get_a_number() {
        let file = |name: &str, place: Option<&str>| Unsaved { name: name.into(), place: place.map(Into::into) };
        let files = [file("Libro", None), file("Libro", Some("/a")), file("Libro", None), file("Otro", None)];
        assert_eq!(names(&files), ["Libro (1)", "Libro", "Libro (2)", "Otro"]);
    }
}
