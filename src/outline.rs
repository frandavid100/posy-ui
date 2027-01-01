//! La estructura del documento: una lista con niveles que se pliegan, y un filtro por tipo.
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

use gtk::{glib, prelude::*};

use crate::{
    i18n::{fill, text},
    rows::{self, List, Rows},
    style,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Lo que la app necesita para llegar hasta él. No se puede repetir.
    pub id: String,
    pub label: String,
    /// Sin icono, es un título.
    pub icon: Option<&'static str>,
    pub level: u8,
    /// A qué entrada del filtro pertenece, contando desde cero, o `None` si solo agrupa a otros.
    pub kind: Option<usize>,
}

pub struct Outline {
    pub root: gtk::Box,
    state: Rc<State>,
}

type Run = RefCell<Option<Rc<dyn Fn(&str)>>>;
type Menu = Rc<dyn Fn(&str, f64, f64) -> bool>;

struct State {
    filter: gtk::DropDown,
    list: gtk::ListBox,
    empty: gtk::Box,
    items: RefCell<Vec<Item>>,
    /// Los que se ven, y si están plegados. Los que no tienen nada debajo, `None`.
    rows: List<(Item, Option<bool>)>,
    collapsed: RefCell<HashSet<String>>,
    selected: RefCell<Option<String>>,
    filling: Cell<bool>,
    run: Run,
}

impl Outline {
    pub(crate) fn new() -> Self {
        style::install();
        let filter = gtk::DropDown::builder().hexpand(true).css_classes(["flat", "posy-choice"]).build();
        filter.update_property(&[gtk::accessible::Property::Label(text("Filter Navigation"))]);
        let choices = gtk::Box::builder().css_classes(["posy-choices"]).visible(false).build();
        choices.append(&filter);
        let list = gtk::ListBox::builder().css_classes(["navigation-sidebar", "posy-outline"]).build();
        list.update_property(&[gtk::accessible::Property::Label(text("Structure"))]);
        let empty = style::empty(text("Nothing to Show"), text("The document has no elements of this type."));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&choices);
        root.append(&list);
        root.append(&empty);
        let state = Rc::new(State {
            filter,
            rows: List::new(&list, 40),
            list,
            empty,
            items: RefCell::default(),
            collapsed: RefCell::default(),
            selected: RefCell::default(),
            filling: Cell::default(),
            run: RefCell::default(),
        });
        state.filter.connect_selected_notify(glib::clone!(
            #[weak]
            state,
            move |_| {
                if !state.filling.get() {
                    state.rebuild();
                }
            }
        ));
        state.list.connect_row_activated(glib::clone!(
            #[weak]
            state,
            move |_, row| {
                let id = state.rows.index(row).and_then(|index| state.rows.with(index, |(item, _)| item.id.clone()));
                let run = state.run.borrow().clone();
                if let (Some(id), Some(run)) = (id, run) {
                    state.selected.replace(Some(id.clone()));
                    run(&id);
                }
            }
        ));
        state.rebuild();
        Self { root, state }
    }

    /// Los tipos del filtro, ya traducidos: «Tablas», «Gráficos»… «Todo» lo pone la pieza.
    pub fn set_kinds(&self, kinds: &[&str]) {
        let names: Vec<&str> = std::iter::once(text("All")).chain(kinds.iter().copied()).collect();
        self.state.filling.set(true);
        self.state.filter.set_model(Some(&gtk::StringList::new(&names)));
        self.state.filling.set(false);
        if let Some(choices) = self.state.filter.parent() {
            choices.set_visible(!kinds.is_empty());
        }
        self.state.rebuild();
    }

    /// Lo que hay, en orden. Con lo mismo que antes no hace nada, así que se puede llamar siempre.
    pub fn set(&self, items: Vec<Item>) {
        if *self.state.items.borrow() != items {
            self.state.items.replace(items);
            self.state.rebuild();
        }
    }

    /// Marca dónde está el usuario. No lo lleva a ningún sitio.
    pub fn select(&self, id: Option<&str>) {
        self.state.selected.replace(id.map(Into::into));
        self.state.mark();
    }

    /// Al elegir una fila, con el ratón o con Intro.
    pub fn connect_activated(&self, run: impl Fn(&str) + 'static) {
        self.state.run.replace(Some(Rc::new(run)));
    }

    /// Con el botón derecho, una pulsación larga o la tecla Menú sobre una fila. Recibe su elemento y el
    /// sitio, contado en `root`: el menú tiene que colgar de ahí, porque las filas se rehacen. Devuelve si
    /// ese elemento tiene menú. Al cerrarse, el foco vuelve a donde estaba.
    pub fn connect_menu(&self, run: impl Fn(&str, f64, f64) -> bool + 'static) {
        let run: Menu = Rc::new(run);
        let open = glib::clone!(
            #[weak(rename_to = state)]
            self.state,
            #[weak(rename_to = root)]
            self.root,
            #[upgrade_or]
            false,
            move |row: Option<gtk::ListBoxRow>, at: Option<(f64, f64)>| {
                let Some(row) = row else { return false };
                let Some(id) = state.rows.index(&row).and_then(|index| state.rows.with(index, |(item, _)| item.id.clone())) else { return false };
                let (x, y) = at.unwrap_or((f64::from(row.width()) / 2.0, f64::from(row.height())));
                // Con el ratón, el sitio viene contado en la lista; con el teclado, en la fila.
                let from: &gtk::Widget = if at.is_some() { state.list.upcast_ref() } else { row.upcast_ref() };
                let point = from.compute_point(&root, &gtk::graphene::Point::new(x as f32, y as f32));
                let focus = root.root().and_then(|window| window.focus());
                let opened = point.is_some_and(|p| run(&id, f64::from(p.x()), f64::from(p.y())));
                if let (true, Some(focus), Some(menu)) = (opened, focus, root.last_child().and_downcast::<gtk::Popover>()) {
                    return_focus(&menu, &focus);
                }
                opened
            }
        );
        let list = &self.state.list;
        let click = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
        click.connect_pressed(glib::clone!(
            #[strong]
            open,
            #[weak]
            list,
            move |click, _, x, y| {
                if open(list.row_at_y(y as i32), Some((x, y))) {
                    click.set_state(gtk::EventSequenceState::Claimed);
                }
            }
        ));
        list.add_controller(click);
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        press.connect_pressed(glib::clone!(
            #[strong]
            open,
            #[weak]
            list,
            move |press, x, y| {
                if open(list.row_at_y(y as i32), Some((x, y))) {
                    press.set_state(gtk::EventSequenceState::Claimed);
                }
            }
        ));
        list.add_controller(press);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            list,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, state| {
                let menu = key == gtk::gdk::Key::Menu || key == gtk::gdk::Key::F10 && state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                let row = list.focus_child().and_downcast::<gtk::ListBoxRow>().filter(|_| menu);
                if open(row, None) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
            }
        ));
        list.add_controller(keys);
    }
}

/// GTK deja el foco en lo que rodea al menú, y con el teclado habría que volver a buscar la fila.
fn return_focus(menu: &gtk::Popover, focus: &gtk::Widget) {
    let focus = focus.downgrade();
    menu.connect_closed(move |menu| {
        let inside = menu.root().and_then(|window| window.focus()).is_some_and(|now| now.is_ancestor(menu));
        if let Some(focus) = focus.upgrade().filter(|focus| inside && focus.is_mapped()) {
            focus.grab_focus();
        }
    });
}

impl State {
    fn rebuild(self: &Rc<Self>) {
        let items = self.items.borrow();
        let kind = self.filter.selected().checked_sub(1).filter(|_| self.filter.selected() != gtk::INVALID_LIST_POSITION).map(|k| k as usize);
        let items = items.as_slice();
        let below = |i: usize| items[i + 1..].iter().take_while(move |next| next.level > items[i].level);
        let mut rows = vec![];
        let mut hidden = None;
        for (i, item) in items.iter().enumerate() {
            if hidden.is_some_and(|level| item.level > level) {
                continue;
            }
            hidden = None;
            // Con filtro se ven también los títulos bajo los que está lo que se busca.
            let fits = |item: &Item| kind.is_none_or(|kind| item.kind == Some(kind));
            if !fits(item) && !below(i).any(fits) {
                continue;
            }
            let parent = below(i).any(fits);
            let closed = parent && self.collapsed.borrow().contains(&item.id);
            if closed {
                hidden = Some(item.level);
            }
            rows.push((item.clone(), parent.then_some(closed)));
        }
        self.empty.set_visible(rows.is_empty());
        self.list.set_visible(!rows.is_empty());
        rows::update(self, rows);
    }

    fn mark(&self) {
        let selected = self.selected.borrow();
        let at = selected.as_ref().and_then(|id| self.rows.position(|(item, _)| item.id == *id));
        let row = at.and_then(|index| self.rows.row(index)).and_downcast::<gtk::ListBoxRow>();
        if self.list.selected_row() != row {
            self.list.select_row(row.as_ref());
        }
    }

    fn row(self: &Rc<Self>, item: &Item, closed: Option<bool>) -> gtk::ListBoxRow {
        let line = gtk::Box::builder().spacing(6).margin_start(i32::from(item.level.min(8)) * 12).build();
        let arrow = gtk::Button::builder().css_classes(["flat", "posy-expander"]).valign(gtk::Align::Center).build();
        if let Some(closed) = closed {
            arrow.set_icon_name(if closed { "pan-end-symbolic" } else { "pan-down-symbolic" });
            let tip = fill(text(if closed { "Expand “{name}”" } else { "Collapse “{name}”" }), &[("name", &item.label)]);
            arrow.set_tooltip_text(Some(&tip));
            arrow.update_property(&[gtk::accessible::Property::Label(&tip)]);
            let id = item.id.clone();
            arrow.connect_clicked(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |_| state.toggle(&id)
            ));
        } else {
            arrow.set_opacity(0.0);
            arrow.set_can_target(false);
            arrow.set_focusable(false);
        }
        line.append(&arrow);
        if let Some(icon) = item.icon {
            line.append(&gtk::Image::from_icon_name(icon));
        }
        let label = gtk::Label::builder().label(&item.label).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).has_tooltip(true).build();
        // Solo si no cabe: entero, el rótulo repetiría lo que ya se lee y taparía el menú de la fila.
        label.connect_query_tooltip(|label, _, _, _, tip| {
            tip.set_text(Some(&label.label()));
            label.layout().is_ellipsized()
        });
        if item.icon.is_none() && item.level == 0 {
            label.add_css_class("heading");
        }
        line.append(&label);
        let row = gtk::ListBoxRow::builder().child(&line).build();
        row.update_property(&[gtk::accessible::Property::Label(&item.label)]);
        row
    }

    fn toggle(self: &Rc<Self>, id: &str) {
        let mut collapsed = self.collapsed.borrow_mut();
        if !collapsed.remove(id) {
            collapsed.insert(id.into());
        }
        drop(collapsed);
        self.rebuild();
        // El botón pulsado ya no existe: el foco pasa al nuevo.
        if let Some(row) = self.rows.position(|(item, _)| item.id == id).and_then(|at| rows::reach(self, at)) {
            row.grab_focus();
            row.child_focus(gtk::DirectionType::TabForward);
        }
    }
}

impl Rows for State {
    type Item = (Item, Option<bool>);

    fn rows(&self) -> &List<(Item, Option<bool>)> {
        &self.rows
    }

    fn key((item, _): &(Item, Option<bool>)) -> String {
        item.id.clone()
    }

    fn build(self: &Rc<Self>, (item, closed): &(Item, Option<bool>)) -> gtk::Widget {
        self.row(item, *closed).upcast()
    }

    fn filled(&self) {
        self.mark();
    }

    fn refocus(&self, row: Option<&gtk::Widget>) {
        row.unwrap_or(self.filter.upcast_ref()).grab_focus();
    }
}
