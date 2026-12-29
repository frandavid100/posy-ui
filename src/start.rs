//! Inicio: los documentos por recuperar y las plantillas, en una pestaña que aún no se ha tocado.
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::{
    i18n::{fill, text},
    style,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Lo que la app necesita para encontrarlo: el identificador de la copia o la ruta.
    pub id: String,
    pub name: String,
    /// La fecha de la copia, ya escrita.
    pub detail: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Recovery,
    Template,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Recover(String),
    /// Ya confirmado por el usuario.
    Discard(String),
    Template(String),
    TemplatesFolder,
}

/// El ancho de las miniaturas, el mismo que en Leaf.
const WIDTH: i32 = 168;

pub struct Start {
    pub root: gtk::Box,
    pub(crate) footer: gtk::Box,
    groups: [Group; 2],
    run: Rc<Run>,
}

type Run = RefCell<Option<Rc<dyn Fn(Choice)>>>;

/// La miniatura, y un candado para cuando no se puede enseñar.
struct Preview {
    root: gtk::Overlay,
    picture: gtk::Picture,
    lock: gtk::Image,
}

struct Group {
    root: gtk::Box,
    cards: RefCell<Vec<(Card, Preview)>>,
}

impl Start {
    pub(crate) fn new() -> Self {
        style::install();
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-start"]).build();
        let groups = [(); 2].map(|_| {
            let group = gtk::Box::builder().orientation(gtk::Orientation::Vertical).visible(false).build();
            root.append(&group);
            Group { root: group, cards: RefCell::default() }
        });
        let run: Rc<Run> = Rc::default();
        let label = gtk::Label::builder().label(text("Open Templates Folder")).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let folder = gtk::Button::builder().child(&label).hexpand(true).tooltip_text(text("Open Templates Folder")).build();
        folder.connect_clicked(glib::clone!(
            #[weak]
            run,
            move |_| choose(&run, Choice::TemplatesFolder)
        ));
        let footer = gtk::Box::builder().css_classes(["posy-add"]).valign(gtk::Align::End).build();
        footer.append(&folder);
        Self { root, footer, groups, run }
    }

    /// Lo que se ha elegido. Descartar ya viene confirmado.
    pub fn connect_choice(&self, run: impl Fn(Choice) + 'static) {
        self.run.replace(Some(Rc::new(run)));
    }

    /// Cambia las tarjetas de un grupo, en el orden dado. Las que siguen conservan su miniatura.
    pub fn set(&self, kind: Kind, cards: Vec<Card>) {
        let group = &self.groups[kind as usize];
        if group.cards.borrow().iter().map(|(card, _)| card).eq(&cards) {
            return;
        }
        let old = group.cards.take();
        while let Some(child) = group.root.first_child() {
            group.root.remove(&child);
        }
        group.root.set_visible(!cards.is_empty());
        let new = cards.into_iter().map(|card| {
            let picture = gtk::Picture::builder().can_shrink(true).halign(gtk::Align::Center).overflow(gtk::Overflow::Hidden).css_classes(["posy-thumbnail"]).build();
            let lock = gtk::Image::builder().icon_name("system-lock-screen-symbolic").pixel_size(32).css_classes(["posy-lock"]).can_target(false).visible(false).build();
            let root = gtk::Overlay::builder().child(&picture).halign(gtk::Align::Center).build();
            root.add_overlay(&lock);
            let preview = Preview { root, picture, lock };
            let before = old.iter().find(|(o, _)| o.id == card.id && o.detail == card.detail).map(|(_, p)| p);
            paint(&preview.picture, before.and_then(|p| p.picture.paintable()).as_ref());
            let button = self.card(kind, &card, &preview);
            group.root.append(&button);
            if before.is_some_and(|p| p.lock.get_visible()) {
                preview.set_locked(true);
            }
            (card, preview)
        });
        let new = new.collect();
        group.cards.replace(new);
    }

    /// Pone la miniatura cuando la app la tiene dibujada; se ajusta al ancho del panel.
    pub fn set_preview(&self, kind: Kind, id: &str, image: &impl IsA<gdk::Paintable>) {
        if let Some((_, preview)) = self.groups[kind as usize].cards.borrow().iter().find(|(card, _)| card.id == id) {
            preview.set_locked(false);
            paint(&preview.picture, Some(image.upcast_ref()));
        }
    }

    /// Pone un candado en vez de la miniatura, en un documento con contraseña. `set_preview` lo quita.
    pub fn set_locked(&self, kind: Kind, id: &str) {
        if let Some((_, preview)) = self.groups[kind as usize].cards.borrow().iter().find(|(card, _)| card.id == id) {
            paint(&preview.picture, None);
            preview.set_locked(true);
        }
    }

    fn card(&self, kind: Kind, card: &Card, preview: &Preview) -> gtk::Overlay {
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(5).build();
        content.append(&preview.root);
        let label = |text: &str, lines: i32| {
            // Llena el ancho de la miniatura y nunca pide más.
            gtk::Label::builder()
                .label(text)
                .wrap(lines > 1)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .lines(lines)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .max_width_chars(1)
                .build()
        };
        content.append(&label(&card.name, 2));
        let mut name = card.name.clone();
        if let Some(detail) = &card.detail {
            let detail_label = label(detail, 1);
            detail_label.add_css_class("dim-label");
            detail_label.add_css_class("posy-detail");
            content.append(&detail_label);
            name = format!("{name}, {detail}");
        }
        // Una imagen más ancha que la miniatura no ensancha la tarjeta.
        let content = adw::Clamp::builder().child(&content).maximum_size(WIDTH).tightening_threshold(WIDTH).build();
        let button = gtk::Button::builder().child(&content).tooltip_text(&name).halign(gtk::Align::Center).css_classes(["flat", "posy-card"]).build();
        button.update_property(&[gtk::accessible::Property::Label(&name)]);
        let (run, id) = (Rc::downgrade(&self.run), card.id.clone());
        button.connect_clicked(move |_| {
            let choice = if kind == Kind::Recovery { Choice::Recover(id.clone()) } else { Choice::Template(id.clone()) };
            run.upgrade().iter().for_each(|run| choose(run, choice.clone()));
        });
        let overlay = gtk::Overlay::builder().child(&button).halign(gtk::Align::Center).build();
        if kind == Kind::Recovery {
            let tip = fill(text("Discard recovery of “{name}”"), &[("name", &card.name)]);
            let discard =
                gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(&tip).halign(gtk::Align::End).valign(gtk::Align::Start).css_classes(["posy-discard"]).build();
            discard.update_property(&[gtk::accessible::Property::Label(&tip)]);
            let (run, card) = (Rc::downgrade(&self.run), card.clone());
            discard.connect_clicked(move |button| {
                let (run, card, button) = (run.clone(), card.clone(), button.clone());
                glib::spawn_future_local(async move {
                    if confirm(&button, &card.name).await
                        && let Some(run) = run.upgrade()
                    {
                        choose(&run, Choice::Discard(card.id));
                    }
                });
            });
            overlay.add_overlay(&discard);
        }
        overlay
    }
}

impl Preview {
    fn set_locked(&self, locked: bool) {
        self.lock.set_visible(locked);
        // El botón ya tiene su nombre; esto se lee después.
        if let Some(button) = self.root.ancestor(gtk::Button::static_type()) {
            button.update_property(&[gtk::accessible::Property::Description(if locked { text("Password Protected") } else { "" })]);
        }
    }
}

fn choose(run: &Run, choice: Choice) {
    // Copia: la app puede cambiar el aviso o las tarjetas mientras responde.
    let run = run.borrow().clone();
    if let Some(run) = run {
        run(choice);
    }
}

fn paint(picture: &gtk::Picture, image: Option<&gdk::Paintable>) {
    let ratio = image.map(|i| i.intrinsic_aspect_ratio()).filter(|r| *r > 0.0).unwrap_or(1.6);
    // Una página vertical, como en Leaf, no pasa de vez y media su ancho.
    picture.set_size_request(WIDTH, ((WIDTH as f64 / ratio) as i32).min(WIDTH * 3 / 2));
    picture.set_paintable(image);
}

async fn confirm(parent: &impl IsA<gtk::Widget>, name: &str) -> bool {
    let body = fill(text("The recovery copy of “{name}” will be permanently deleted. This cannot be undone."), &[("name", name)]);
    let dialog = adw::AlertDialog::new(Some(text("Discard Recovery?")), Some(&body));
    dialog.add_responses(&[("cancel", text("Cancel")), ("discard", text("Discard"))]);
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.choose_future(Some(parent)).await == "discard"
}

/// La carpeta de plantillas del sistema, o `None` si el usuario no tiene.
pub fn templates_folder() -> Option<PathBuf> {
    // Sin carpeta propia, el sistema puede devolver la personal: ahí no se busca.
    glib::user_special_dir(glib::UserDirectory::Templates).filter(|folder| *folder != glib::home_dir())
}

/// Las plantillas con alguna de esas extensiones, de la más reciente a la más antigua. Lee el
/// disco: conviene llamarla con `gio::spawn_blocking`.
pub fn templates(folder: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let fits = |path: &Path| {
        let hidden = path.file_name().is_none_or(|name| name.to_string_lossy().starts_with(['.', '~']));
        !hidden && path.extension().is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
    };
    let mut files: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| fits(path))
        .filter_map(|path| Some((path.metadata().ok().filter(|m| m.is_file())?.modified().ok()?, path)))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    files.into_iter().map(|(_, path)| path).collect()
}
