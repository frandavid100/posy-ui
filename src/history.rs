//! Deshacer y rehacer, cada uno con la lista de sus pasos.
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::i18n::{fill as fill_text, text};

/// Los pasos que enseña cada lista.
const SHOWN: usize = 20;

/// Lo que cabe en la cabecera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// Los dos botones con sus listas.
    Full,
    /// Solo los dos botones.
    Buttons,
    /// Nada: las dos órdenes pasan a [`History::menu`].
    Menu,
}

/// Los dos botones de la cabecera.
pub struct History {
    pub root: gtk::Box,
    /// Una sección para el menú del documento. Está vacía mientras los botones se ven.
    pub menu: gio::Menu,
    /// Las flechas y la línea que las separa del botón.
    arrows: Vec<gtk::Widget>,
    actions: [String; 2],
}

impl History {
    /// `undo` y `redo` son las acciones de la app, que las desactiva cuando no hay pasos.
    ///
    /// `steps` da los pasos de deshacer (`false`) o de rehacer (`true`) al abrir su lista, ya
    /// traducidos y con el más reciente primero. Un `None` se junta con el paso que le sigue, por
    /// ejemplo al escribir varias letras. `travel` recorre ese número de pasos y debe devolver el
    /// foco al documento.
    pub fn new(undo: &str, redo: &str, steps: impl Fn(bool) -> Vec<Option<String>> + 'static, travel: impl Fn(bool, usize) + 'static) -> Rc<History> {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let (steps, travel) = (Rc::new(steps), Rc::new(travel));
        let mut arrows = vec![];
        for (redo, action) in [(false, undo), (true, redo)] {
            let (icon, name, tooltip, list) = names(redo);
            let menu = gio::Menu::new();
            let popover = gtk::PopoverMenu::from_model(Some(&menu));
            let button = adw::SplitButton::builder().icon_name(icon).tooltip_text(tooltip).dropdown_tooltip(list).popover(&popover).css_classes(["flat"]).build();
            button.set_detailed_action_name(action);
            root.append(&button);

            let go = gio::SimpleAction::new("travel", Some(glib::VariantTy::UINT32));
            go.connect_activate(glib::clone!(
                #[weak]
                popover,
                #[strong]
                travel,
                move |_, count| {
                    popover.popdown();
                    if let Some(count) = count.and_then(|c| c.get::<u32>()) {
                        travel(redo, count as usize);
                    }
                }
            ));
            let group = gio::SimpleActionGroup::new();
            group.add_action(&go);
            popover.insert_action_group("posy-history", Some(&group));

            let (Some(body), Some(arrow)) = (button.first_child(), button.last_child()) else { continue };
            body.update_property(&[gtk::accessible::Property::Label(name)]);
            arrow.update_property(&[gtk::accessible::Property::Label(list)]);
            body.bind_property("sensitive", &arrow, "sensitive").sync_create().build();
            // Se llena antes de abrirse: si no, el foco del teclado se pierde con las filas viejas.
            if let Some(arrow) = arrow.downcast_ref::<gtk::MenuButton>() {
                let (steps, action) = (steps.clone(), action.to_owned());
                arrow.set_create_popup_func(move |_| fill(&menu, &steps(redo), redo, &action));
            }
            arrows.extend(arrow.prev_sibling());
            arrows.push(arrow);
        }
        Rc::new(History { root, menu: gio::Menu::new(), arrows, actions: [undo.to_owned(), redo.to_owned()] })
    }

    /// Lo que se ve cuando la cabecera tiene más o menos sitio.
    pub fn set_room(&self, room: Room) {
        self.root.set_visible(room != Room::Menu);
        self.arrows.iter().for_each(|part| part.set_visible(room == Room::Full));
        self.menu.remove_all();
        if room == Room::Menu {
            for (redo, action) in [false, true].into_iter().zip(&self.actions) {
                self.menu.append(Some(names(redo).1), Some(action));
            }
        }
    }

    /// Lo mismo, mientras se cumpla la condición de `point`.
    pub fn set_room_at(self: &Rc<Self>, point: &adw::Breakpoint, room: Room) {
        let history = self.clone();
        point.connect_apply(move |_| history.set_room(room));
        let history = self.clone();
        point.connect_unapply(move |_| history.set_room(Room::Full));
    }
}

/// Icono, nombre, ayuda del botón y ayuda de su lista.
fn names(redo: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if redo {
        ("edit-redo-symbolic", text("Redo"), text("Redo (Ctrl+Shift+Z)"), text("Redo History"))
    } else {
        ("edit-undo-symbolic", text("Undo"), text("Undo (Ctrl+Z)"), text("Undo History"))
    }
}

fn fill(menu: &gio::Menu, steps: &[Option<String>], redo: bool, action: &str) {
    menu.remove_all();
    let rows = steps.iter().enumerate().filter_map(|(i, step)| Some((i + 1, step.as_ref()?)));
    for (count, step) in rows.take(SHOWN) {
        let mut label = step.replace('_', "__");
        if count > 1 {
            label = fill_text(text("{action} ({count} steps)"), &[("action", &label), ("count", &count.to_string())]);
        }
        let item = gio::MenuItem::new(Some(&label), None);
        item.set_action_and_target_value(Some("posy-history.travel"), Some(&(count as u32).to_variant()));
        if count == 1 {
            item.set_attribute_value("accel", Some(&if redo { "<Control><Shift>z" } else { "<Control>z" }.to_variant()));
        }
        menu.append_item(&item);
    }
    // La acción puede servir sin pasos: en Stem, deshacer también deja una celda a medias.
    if menu.n_items() == 0 {
        menu.append(Some(names(redo).1), Some(action));
    }
}
