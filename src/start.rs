//! Inicio: los documentos por recuperar, las plantillas y el historial, en una pestaña que aún no se ha tocado.
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use crate::{
    i18n::{fill, text},
    style,
    thumbnails::{self, Thumbnail},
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
    /// El historial. Lo llena [`Start::show_recent`].
    Recent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Recover(String),
    /// Ya confirmado por el usuario.
    Discard(String),
    Template(String),
    TemplatesFolder,
    /// La dirección de un reciente, como la da [`recent`].
    Open(String),
}

/// Cuántos recientes se ven; en el menú de la app hay los mismos.
const RECENT: usize = 10;

/// El ancho de las miniaturas, el mismo que en Leaf.
const WIDTH: i32 = 168;
const SMALL: i32 = 56;

const LOCK: &str = "system-lock-screen-symbolic";

pub struct Start {
    pub root: gtk::Box,
    pub(crate) footer: gtk::Box,
    groups: [Group; 3],
    run: Rc<Run>,
}

type Run = RefCell<Option<Rc<dyn Fn(Choice)>>>;

/// La miniatura, y un icono para cuando no hay: un candado o el tipo de archivo.
#[derive(Clone)]
struct Preview {
    root: gtk::Overlay,
    picture: gtk::Picture,
    icon: gtk::Image,
    width: i32,
}

struct Group {
    root: gtk::Box,
    /// Solo sale si también hay historial.
    title: gtk::Label,
    cards: RefCell<Vec<(Card, Preview)>>,
}

impl Start {
    pub(crate) fn new() -> Self {
        style::install();
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-start"]).build();
        let column = || gtk::Box::builder().orientation(gtk::Orientation::Vertical).visible(false).build();
        let title = |name: &str| gtk::Label::builder().label(name).xalign(0.0).css_classes(["heading", "posy-section"]).build();
        let groups = [text("Recoverable"), text("Templates"), text("History")].map(|name| Group { root: column(), title: title(name), cards: RefCell::default() });
        for group in &groups {
            root.append(&group.title);
            root.append(&group.root);
        }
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
        let start = Self { root, footer, groups, run };
        start.name_groups();
        start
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
            let width = if kind == Kind::Recent && small() { SMALL } else { WIDTH };
            let picture = gtk::Picture::builder()
                .can_shrink(true)
                .halign(gtk::Align::Center)
                .valign(gtk::Align::Center)
                .overflow(gtk::Overflow::Hidden)
                .css_classes(["posy-thumbnail"])
                .build();
            let size = if width == WIDTH { 32 } else { 16 };
            let icon = gtk::Image::builder().pixel_size(size).css_classes(["posy-lock"]).can_target(false).visible(false).build();
            let root = gtk::Overlay::builder().halign(gtk::Align::Center).valign(gtk::Align::Center).build();
            if width == WIDTH {
                root.set_child(Some(&picture));
            } else {
                // Encima y no dentro, para que la imagen no pida su tamaño.
                picture.set_halign(gtk::Align::Fill);
                picture.set_valign(gtk::Align::Fill);
                root.add_overlay(&picture);
            }
            root.add_overlay(&icon);
            let preview = Preview { root, picture, icon, width };
            let before = old.iter().find(|(o, _)| o.id == card.id && o.detail == card.detail).map(|(_, p)| p);
            preview.paint(before.and_then(|p| p.picture.paintable()).as_ref());
            let button = self.card(kind, &card, &preview);
            group.root.append(&button);
            if before.is_some_and(Preview::is_locked) {
                preview.lock();
            } else if kind == Kind::Recent && preview.picture.paintable().is_none() {
                let (kind, _) = gio::content_type_guess(Some(&card.name), None::<&[u8]>);
                preview.icon.set_from_gicon(&gio::content_type_get_symbolic_icon(&kind));
                preview.icon.set_visible(true);
            }
            (card, preview)
        });
        let new = new.collect();
        group.cards.replace(new);
        self.name_groups();
    }

    /// Llena el historial con lo que la app ha apuntado con su nombre en `gtk::RecentManager`, y con las
    /// miniaturas de [`thumbnails::keep`]. No abre ningún archivo. Hay que llamarla al enseñar el panel y
    /// cuando avise `gtk::RecentManager`.
    pub fn show_recent(&self, app: &str) {
        let cards = recent(app);
        let ids: Vec<_> = cards.iter().map(|card| card.id.clone()).collect();
        self.set(Kind::Recent, cards);
        let group = &self.groups[Kind::Recent as usize];
        let previews: Vec<_> = group.cards.borrow().iter().map(|(_, preview)| preview.clone()).collect();
        let app = app.to_owned();
        glib::spawn_future_local(async move {
            let Ok(found) = gio::spawn_blocking(move || thumbnails::load(&app, &ids)).await else { return };
            for (preview, found) in previews.iter().zip(found) {
                match found {
                    Some(Thumbnail::Image(image)) => preview.show(image.upcast_ref()),
                    Some(Thumbnail::Locked) => preview.lock(),
                    None => {}
                }
            }
        });
    }

    /// Con historial, cada grupo lleva su título; sin él, como en Leaf, no hacen falta.
    fn name_groups(&self) {
        let any = |kind: Kind| !self.groups[kind as usize].cards.borrow().is_empty();
        for kind in [Kind::Recovery, Kind::Template, Kind::Recent] {
            self.groups[kind as usize].title.set_visible(any(Kind::Recent) && any(kind));
        }
    }

    /// Pone la miniatura cuando la app la tiene dibujada; se ajusta al ancho del panel.
    pub fn set_preview(&self, kind: Kind, id: &str, image: &impl IsA<gdk::Paintable>) {
        if let Some((_, preview)) = self.groups[kind as usize].cards.borrow().iter().find(|(card, _)| card.id == id) {
            preview.show(image.upcast_ref());
        }
    }

    /// Pone un candado en vez de la miniatura, en un documento con contraseña. `set_preview` lo quita.
    pub fn set_locked(&self, kind: Kind, id: &str) {
        if let Some((_, preview)) = self.groups[kind as usize].cards.borrow().iter().find(|(card, _)| card.id == id) {
            preview.lock();
        }
    }

    fn card(&self, kind: Kind, card: &Card, preview: &Preview) -> gtk::Overlay {
        if preview.width == SMALL {
            return self.row(card, preview);
        }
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
                .justify(gtk::Justification::Center)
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
            let choice = match kind {
                Kind::Recovery => Choice::Recover,
                Kind::Template => Choice::Template,
                Kind::Recent => Choice::Open,
            }(id.clone());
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

    fn row(&self, card: &Card, preview: &Preview) -> gtk::Overlay {
        let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).hexpand(true).build();
        let label = |text: &str, lines: i32| {
            gtk::Label::builder().label(text).xalign(0.0).wrap(lines > 1).wrap_mode(gtk::pango::WrapMode::WordChar).lines(lines).ellipsize(gtk::pango::EllipsizeMode::End).build()
        };
        texts.append(&label(&card.name, 2));
        let mut name = card.name.clone();
        if let Some(detail) = &card.detail {
            let detail_label = label(detail, 1);
            detail_label.add_css_class("dim-label");
            detail_label.add_css_class("posy-detail");
            texts.append(&detail_label);
            name = format!("{name}, {detail}");
        }
        let content = gtk::Box::builder().spacing(10).build();
        let place = gtk::Box::builder().width_request(SMALL).build();
        preview.root.set_hexpand(true);
        place.set_hexpand(false);
        place.append(&preview.root);
        content.append(&place);
        content.append(&texts);
        let button = gtk::Button::builder().child(&content).tooltip_text(&name).css_classes(["flat", "posy-row"]).build();
        button.update_property(&[gtk::accessible::Property::Label(&name)]);
        let (run, id) = (Rc::downgrade(&self.run), card.id.clone());
        button.connect_clicked(move |_| run.upgrade().iter().for_each(|run| choose(run, Choice::Open(id.clone()))));
        gtk::Overlay::builder().child(&button).build()
    }
}

/// PROVISIONAL: para comparar los dos tamaños.
fn small() -> bool {
    std::env::var_os("FILAS").is_some()
}

impl Preview {
    fn is_locked(&self) -> bool {
        self.icon.get_visible() && self.icon.icon_name().as_deref() == Some(LOCK)
    }

    fn lock(&self) {
        self.paint(None);
        self.icon.set_icon_name(Some(LOCK));
        self.icon.set_visible(true);
        self.describe(text("Password Protected"));
    }

    fn show(&self, image: &gdk::Paintable) {
        self.icon.set_visible(false);
        self.paint(Some(image));
        self.describe("");
    }

    fn describe(&self, state: &str) {
        // El botón ya tiene su nombre; esto se lee después.
        if let Some(button) = self.root.ancestor(gtk::Button::static_type()) {
            button.update_property(&[gtk::accessible::Property::Description(state)]);
        }
    }

    fn paint(&self, image: Option<&gdk::Paintable>) {
        let ratio = image.map(|i| i.intrinsic_aspect_ratio()).filter(|r| *r > 0.0).unwrap_or(1.6);
        // Una página vertical, como en Leaf, no pasa de vez y media su ancho.
        if self.width == SMALL {
            // Cabe en un cuadrado, para que los nombres queden en línea.
            let (width, height) = if ratio > 1.0 { (SMALL, (SMALL as f64 / ratio) as i32) } else { ((SMALL as f64 * ratio) as i32, SMALL) };
            self.root.set_size_request(width, height);
            self.picture.set_paintable(image);
            return;
        }
        self.picture.set_size_request(self.width, ((self.width as f64 / ratio) as i32).min(self.width * 3 / 2));
        self.picture.set_paintable(image);
    }
}

fn choose(run: &Run, choice: Choice) {
    // Copia: la app puede cambiar el aviso o las tarjetas mientras responde.
    let run = run.borrow().clone();
    if let Some(run) = run {
        run(choice);
    }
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

/// Los archivos que la app ha apuntado con su nombre en la lista de GTK y siguen en su sitio, del
/// último al primero.
pub fn recent(app: &str) -> Vec<Card> {
    let mut items: Vec<_> = gtk::RecentManager::default().items().into_iter().filter(|item| item.has_application(app)).collect();
    items.sort_by_key(|item| std::cmp::Reverse(item.modified().to_unix()));
    let files = items.into_iter().filter(|item| item.exists()).filter_map(|item| Some((item.uri(), gio::File::for_uri(&item.uri()).path()?)));
    files.take(RECENT).map(|(uri, path)| Card { id: uri.into(), name: file_name(&path), detail: folder(&path) }).collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// El nombre de la carpeta. El portal de Flatpak da a cada archivo una ruta propia y guarda la de
/// verdad en un atributo; los portales antiguos no, y entonces no se sabe.
fn folder(path: &Path) -> Option<String> {
    const REAL: &str = "xattr::document-portal.host-path";
    let real = gio::File::for_path(path).query_info(REAL, gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE).ok().and_then(|info| info.attribute_as_string(REAL));
    let real = match real {
        Some(real) => PathBuf::from(real.trim_end_matches("\\x00")),
        None if path.starts_with(glib::user_runtime_dir().join("doc")) => return None,
        None => path.to_path_buf(),
    };
    let folder = real.parent()?;
    Some(if folder == glib::home_dir() { text("Home Folder").into() } else { file_name(folder) }).filter(|name| !name.is_empty())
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
