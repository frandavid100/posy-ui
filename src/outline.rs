//! La estructura del documento: una lista con niveles que se pliegan, y un filtro por tipo.
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

use gtk::{glib, prelude::*};

use crate::{
    access,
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
        access::one_stop(&list);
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
        let label = gtk::Label::builder().label(&item.label).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).tooltip_text(&item.label).build();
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
