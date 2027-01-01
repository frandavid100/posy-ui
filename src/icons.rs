//! Un icono por concepto, el mismo en las tres apps. Los que ya tiene GNOME se usan tal cual.
use std::cell::Cell;

use gtk::{gio, glib};

pub const TEXT: &str = "posy-text-symbolic";
pub const FONT_SIZE: &str = "posy-font-size-symbolic";
/// Color de relleno, de una celda o de una forma.
pub const FILL: &str = "posy-fill-symbolic";
pub const TABLE: &str = "posy-table-symbolic";
/// Combinar celdas.
pub const MERGE: &str = "posy-merge-symbolic";
/// De GNOME, como en Leaf. No lleva flecha, porque su menú también cambia la imagen.
pub const IMAGE: &str = "image-x-generic-symbolic";
pub const IMAGE_POSITION: &str = "posy-image-position-symbolic";
pub const CHART: &str = "posy-chart-symbolic";
pub const SHAPE: &str = "posy-shape-symbolic";
pub const LINK: &str = "posy-link-symbolic";
pub const ALIGN_TOP: &str = "posy-align-top-symbolic";
pub const ALIGN_MIDDLE: &str = "posy-align-middle-symbolic";
pub const ALIGN_BOTTOM: &str = "posy-align-bottom-symbolic";
pub const COMMENT: &str = "posy-comment-symbolic";
/// La pestaña «Asistente» del panel lateral.
pub const ASSISTANT: &str = "posy-assistant-symbolic";
/// La pestaña «Navegación» del panel lateral.
pub const NAVIGATION: &str = "posy-navigation-symbolic";
/// Las opciones del campo de búsqueda.
pub const SEARCH_OPTIONS: &str = "posy-search-options-symbolic";
/// El punto de una pestaña con cambios sin guardar.
pub const UNSAVED: &str = "posy-unsaved-symbolic";

/// Deja los iconos a mano. Las piezas lo hacen solas al crearse; solo hace falta si la app usa un
/// icono antes. Se puede llamar más de una vez, siempre con GTK ya iniciado.
pub fn install() {
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    let Some(display) = gtk::gdk::Display::default() else { return };
    if DONE.replace(true) {
        return;
    }
    let data = glib::Bytes::from_static(include_bytes!(concat!(env!("OUT_DIR"), "/posy.gresource")));
    gio::resources_register(&gio::Resource::from_data(&data).expect("los iconos van dentro de la biblioteca"));
    gtk::IconTheme::for_display(&display).add_resource_path("/io/github/frandavid100/posy/icons");
}
