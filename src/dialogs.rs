//! Las preguntas al cerrar y guardar, y los avisos cuando algo no sale bien.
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
            let row = adw::ActionRow::builder().use_markup(false).title(name).subtitle(place).title_lines(2).subtitle_lines(2).activatable_widget(&check).build();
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
    dialog.set_extra_child(Some(&scrolled(&list)));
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
        parts.iter().for_each(|part| list.append(&adw::ActionRow::builder().use_markup(false).title(part).title_lines(2).build()));
        dialog.set_extra_child(Some(&scrolled(&list)));
    }
    match ask(&dialog, parent, "copy").await.as_str() {
        "copy" => Losses::Copy,
        "overwrite" => Losses::Overwrite,
        _ => Losses::Cancel,
    }
}

/// Intro elige `best`, que va destacada; Escape cancela.
async fn ask(dialog: &adw::AlertDialog, parent: &impl IsA<gtk::Widget>, best: &str) -> gtk::glib::GString {
    dialog.set_response_appearance(best, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(best));
    dialog.set_close_response("cancel");
    dialog.clone().choose_future(Some(parent)).await
}

fn list() -> gtk::ListBox {
    style::install();
    gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list", "posy-list"]).build()
}

fn scrolled(list: &gtk::ListBox) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(LIST_HEIGHT).child(list).build()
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
