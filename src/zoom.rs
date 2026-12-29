//! El zoom en el menú del documento: un solo desplegable con todas las opciones.
use gtk::{gio, glib, prelude::*};

use crate::{i18n::text, style};

const LEVELS: [u32; 6] = [50, 75, 100, 125, 150, 200];
/// El borde interior de la lista, en `style.rs`.
const PADDING: i32 = 6;
const CHILD: &str = "posy-zoom";

/// El desplegable, con el valor actual y su lista.
pub struct Zoom {
    pub root: gtk::MenuButton,
    value: gtk::Label,
}

impl Zoom {
    /// `less` y `more` son las acciones de los dos pasos. `fits` son los ajustes propios de la app,
    /// con su nombre ya traducido y su acción. `level` da la acción de cada tanto por ciento, por
    /// ejemplo `win.zoom(100)`.
    pub fn new(less: &str, more: &str, fits: &[(&str, &str)], level: impl Fn(u32) -> String) -> Zoom {
        style::install();
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let popover = gtk::Popover::builder().child(&list).css_classes(["posy-menu"]).build();

        // Los dos pasos van primero y no cierran la lista, para poder repetirlos.
        let value = gtk::Label::builder().xalign(0.0).hexpand(true).css_classes(["numeric"]).build();
        let current = gtk::Label::builder().hexpand(true).css_classes(["numeric"]).build();
        value.bind_property("label", &current, "label").sync_create().build();
        let step = |icon: &str, name: &str, tooltip: &str, action: &str| {
            let button = gtk::Button::builder().icon_name(icon).tooltip_text(tooltip).css_classes(["flat"]).build();
            button.set_detailed_action_name(action);
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            button
        };
        let steps = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        steps.append(&step("list-remove-symbolic", text("Zoom Out"), text("Zoom Out (Ctrl+-)"), less));
        steps.append(&current);
        steps.append(&step("list-add-symbolic", text("Zoom In"), text("Zoom In (Ctrl++)"), more));
        list.append(&steps);

        let line = || list.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let row = |name: &str, action: &str| {
            let label = gtk::Label::builder().label(name).xalign(0.0).build();
            let button = gtk::Button::builder().child(&label).css_classes(["flat", "posy-row"]).build();
            button.set_detailed_action_name(action);
            let popover = popover.downgrade();
            button.connect_clicked(move |_| {
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
            });
            list.append(&button);
        };
        if !fits.is_empty() {
            line();
            fits.iter().for_each(|(name, action)| row(name, action));
        }
        line();
        LEVELS.iter().for_each(|percent| row(&format!("{percent} %"), &level(*percent)));

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.append(&value);
        content.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
        // Ocupa todo el ancho del menú. Sin la palabra «Zoom» a la vista, la dicen la ayuda y el
        // lector de pantalla.
        let root = gtk::MenuButton::builder().child(&content).popover(&popover).tooltip_text(text("Choose the Zoom")).hexpand(true).build();
        // La lista mide lo mismo que su botón.
        popover.connect_show(glib::clone!(
            #[weak]
            root,
            #[weak]
            list,
            move |_| list.set_width_request(root.width() - 2 * PADDING)
        ));
        let zoom = Zoom { root, value };
        zoom.set(100.0);
        zoom
    }

    /// El sitio de la fila en el modelo del menú. Va en la primera sección.
    pub fn item() -> gio::MenuItem {
        let item = gio::MenuItem::new(None, None);
        item.set_attribute_value("custom", Some(&CHILD.to_variant()));
        item
    }

    /// Pone la fila en el menú que tiene su [`Zoom::item`].
    pub fn attach(&self, menu: &gtk::PopoverMenu) {
        // Elegir un zoom cierra su lista, no el menú que la contiene.
        menu.set_cascade_popdown(false);
        menu.add_child(&self.root, CHILD);
    }

    /// El zoom actual, en tanto por ciento.
    pub fn set(&self, percent: f64) {
        let label = format!("{percent:.0} %");
        self.root.update_property(&[gtk::accessible::Property::Label(&format!("Zoom: {label}"))]);
        self.value.set_label(&label);
    }
}
