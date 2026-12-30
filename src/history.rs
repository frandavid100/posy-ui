//! Deshacer y rehacer, cada uno con la lista de sus pasos.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gio, glib};

use crate::{
    i18n::{fill as fill_text, text},
    keys,
};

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
    redo: adw::SplitButton,
    room: Cell<Room>,
    repeat: Rc<Repeat>,
}

/// Lo que hace el botón de rehacer cuando no hay nada que rehacer.
#[derive(Default)]
struct Repeat {
    on: Cell<bool>,
    source: RefCell<Option<Source>>,
}

#[derive(Clone)]
struct Source {
    action: String,
    recent: Rc<dyn Fn() -> Vec<String>>,
    run: Rc<dyn Fn(usize)>,
}

impl Repeat {
    fn source(&self) -> Option<Source> {
        self.source.borrow().clone().filter(|_| self.on.get())
    }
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
        let repeat = Rc::new(Repeat::default());
        let mut last = None;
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
                #[strong]
                repeat,
                move |_, count| {
                    popover.popdown();
                    let Some(count) = count.and_then(|c| c.get::<u32>()) else { return };
                    match repeat.source().filter(|_| redo) {
                        Some(source) => (source.run)(count as usize),
                        None => travel(redo, count as usize),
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
                let (steps, action, repeat) = (steps.clone(), action.to_owned(), repeat.clone());
                arrow.set_create_popup_func(move |_| match repeat.source().filter(|_| redo) {
                    Some(source) => fill_repeat(&menu, &(source.recent)()),
                    None => fill(&menu, &steps(redo), redo, &action),
                });
            }
            arrows.extend(arrow.prev_sibling());
            arrows.push(arrow);
            last = Some(button);
        }
        let actions = [undo.to_owned(), redo.to_owned()];
        let redo = last.expect("los dos botones están creados");
        Rc::new(History { root, menu: gio::Menu::new(), arrows, actions, redo, room: Cell::new(Room::Full), repeat })
    }

    /// Permite que el botón de rehacer repita las últimas acciones, como en Leaf. `action` repite la
    /// última. `recent` da sus nombres al abrir la lista, con la más reciente primero, y `run`
    /// repite ese número de ellas, en el orden en que se hicieron.
    pub fn set_repeat(&self, action: &str, recent: impl Fn() -> Vec<String> + 'static, run: impl Fn(usize) + 'static) {
        self.repeat.source.replace(Some(Source { action: action.to_owned(), recent: Rc::new(recent), run: Rc::new(run) }));
        self.show_redo();
    }

    /// Cambia el botón de rehacer por el de repetir, o al revés. La app lo pide cuando no queda nada
    /// que rehacer y sí algo que repetir.
    pub fn show_repeat(&self, on: bool) {
        if self.repeat.on.replace(on) != on {
            self.show_redo();
        }
    }

    fn show_redo(&self) {
        let (icon, name, tooltip, list) = match self.repeat.source() {
            Some(_) => ("view-refresh-symbolic", text("Repeat Last Action"), text("Repeat Last Action").into(), text("Repeat History")),
            None => names(true),
        };
        self.redo.set_icon_name(icon);
        self.redo.set_tooltip_text(Some(&tooltip));
        self.redo.set_dropdown_tooltip(list);
        self.redo.set_detailed_action_name(&self.redo_action());
        for (part, name) in [(self.redo.first_child(), name), (self.redo.last_child(), list)] {
            if let Some(part) = part {
                part.update_property(&[gtk::accessible::Property::Label(name)]);
            }
        }
        self.set_room(self.room.get());
    }

    fn redo_action(&self) -> String {
        self.repeat.source().map_or_else(|| self.actions[1].clone(), |source| source.action)
    }

    /// Lo que se ve cuando la cabecera tiene más o menos sitio.
    pub fn set_room(&self, room: Room) {
        self.room.set(room);
        self.root.set_visible(room != Room::Menu);
        self.arrows.iter().for_each(|part| part.set_visible(room == Room::Full));
        self.menu.remove_all();
        if room == Room::Menu {
            self.menu.append(Some(names(false).1), Some(&self.actions[0]));
            let name = if self.repeat.source().is_some() { text("Repeat Last Action") } else { names(true).1 };
            self.menu.append(Some(name), Some(&self.redo_action()));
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

const UNDO: &str = "<Control>z";
const REDO: &str = "<Control><Shift>z";

/// Icono, nombre, ayuda del botón y ayuda de su lista.
fn names(redo: bool) -> (&'static str, &'static str, String, &'static str) {
    if redo {
        ("edit-redo-symbolic", text("Redo"), keys::tip(text("Redo (Ctrl+Shift+Z)"), text("Redo"), REDO), text("Redo History"))
    } else {
        ("edit-undo-symbolic", text("Undo"), keys::tip(text("Undo (Ctrl+Z)"), text("Undo"), UNDO), text("Undo History"))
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
            item.set_attribute_value("accel", Some(&keys::accel(if redo { REDO } else { UNDO }).to_variant()));
        }
        menu.append_item(&item);
    }
    // La acción puede servir sin pasos: en Stem, deshacer también deja una celda a medias.
    if menu.n_items() == 0 {
        menu.append(Some(names(redo).1), Some(action));
    }
}

/// Cada fila repite las acciones que nombra. Si son muchas, solo se ven la primera y la última.
fn fill_repeat(menu: &gio::Menu, recent: &[String]) {
    menu.remove_all();
    for count in 1..=recent.len().min(SHOWN) {
        let names = match &recent[..count] {
            [last, .., first] if count > 3 => format!("{first} → … → {last}"),
            names => names.iter().rev().map(String::as_str).collect::<Vec<_>>().join(" → "),
        };
        let mut label = names.replace('_', "__");
        if count > 1 {
            label = fill_text(text("{action} ({count} steps)"), &[("action", &label), ("count", &count.to_string())]);
        }
        let item = gio::MenuItem::new(Some(&label), None);
        item.set_action_and_target_value(Some("posy-history.travel"), Some(&(count as u32).to_variant()));
        menu.append_item(&item);
    }
}
