//! «Personalizar la barra»: quien usa la app elige qué herramientas se ven siempre, cuáles si hay
//! sitio y cuáles esperan en ⋮, y en qué orden. Como en las preferencias de Leaf.
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::{
    Placement, Tool, Toolbar,
    i18n::{fill, text},
    style,
};

const PLACES: [(Placement, &str); 3] = [(Placement::Always, "always"), (Placement::IfRoom, "room"), (Placement::More, "more")];

thread_local! {
    /// Las barras de todas las ventanas y pestañas, que cambian a la vez.
    static BARS: RefCell<Vec<Weak<Toolbar>>> = const { RefCell::new(Vec::new()) };
}

impl Toolbar {
    /// Añade «Personalizar la barra…» a ⋮. `saved` es lo último que recibió `save`, o un texto vacío.
    /// La app solo tiene que guardarlo. Un cambio se ve a la vez en todas las barras de la app.
    pub fn set_customizable(self: &Rc<Self>, saved: &str, save: impl Fn(&str) + 'static) {
        self.save.replace(Some(Rc::new(save)));
        BARS.with_borrow_mut(|bars| {
            bars.retain(|bar| bar.upgrade().is_some_and(|bar| !Rc::ptr_eq(&bar, self)));
            bars.push(Rc::downgrade(self));
        });
        self.arrange(saved);
    }

    /// Abre la ventana en la que se elige.
    pub fn customize(self: &Rc<Self>, parent: &impl IsA<gtk::Widget>) {
        let page = adw::PreferencesPage::new();
        let about = text("Each tool is always in the toolbar, only if there is room, or in More Options. Drag the tools to change their order.");
        let mut about = Some(about);
        for (index, group) in self.groups.iter().enumerate() {
            if !group.ordered().iter().any(|tool| !tool.only) {
                continue;
            }
            let section = adw::PreferencesGroup::builder().title(glib::markup_escape_text(&group.title)).build();
            section.set_description(about.take());
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
            Section { bar: Rc::downgrade(self), group: index, list: list.downgrade() }.populate(None);
            section.add(&list);
            page.add(&section);
        }
        let dialog = adw::PreferencesDialog::builder().title(text("Customize Toolbar")).search_enabled(false).build();
        dialog.add(&page);
        dialog.present(Some(parent));
    }

    /// El sitio y el orden de todas las herramientas: `bold=always;size=room`.
    fn arrangement(&self) -> String {
        let key = |tool: &Tool| PLACES.iter().find(|(place, _)| *place == tool.placement.get()).map_or("", |(_, key)| key);
        self.tools().map(|tool| format!("{}={}", tool.id, key(tool))).collect::<Vec<_>>().join(";")
    }

    /// Las herramientas que `saved` no nombra, como las de una versión nueva, se quedan como estaban
    /// y van detrás.
    fn arrange(&self, saved: &str) {
        let saved: Vec<(&str, &str)> = saved.split(';').filter_map(|entry| entry.split_once('=')).collect();
        for group in &self.groups {
            for tool in &group.tools {
                let key = saved.iter().find(|(id, _)| *id == tool.id).map(|(_, key)| *key);
                if let Some((place, _)) = PLACES.iter().find(|(_, own)| Some(*own) == key) {
                    tool.placement.set(*place);
                }
            }
            let turn = |index: &usize| saved.iter().position(|(id, _)| *id == group.tools[*index].id).unwrap_or(usize::MAX);
            group.order.borrow_mut().sort_by_key(turn);
        }
        self.layout();
    }

    fn arranged(&self) {
        let now = self.arrangement();
        let bars: Vec<_> = BARS.with_borrow(|bars| bars.iter().filter_map(Weak::upgrade).collect());
        bars.iter().for_each(|bar| bar.arrange(&now));
        let save = self.save.borrow().clone();
        if let Some(save) = save {
            save(&now);
        }
    }
}

/// La lista de un grupo.
#[derive(Clone)]
struct Section {
    bar: Weak<Toolbar>,
    group: usize,
    list: glib::WeakRef<gtk::ListBox>,
}

impl Section {
    /// Las herramientas que se pueden colocar, con su sitio. Las que solo salen con su elemento no.
    fn tools(&self) -> Vec<(&'static str, Placement)> {
        let bar = self.bar.upgrade();
        let tools = bar.iter().flat_map(|bar| bar.groups[self.group].ordered().into_iter().map(|tool| (tool.id, tool.placement.get(), tool.only)).collect::<Vec<_>>());
        tools.filter(|(_, _, only)| !only).map(|(id, place, _)| (id, place)).collect()
    }

    fn shown(&self) -> Vec<&'static str> {
        self.tools().into_iter().filter(|(_, place)| *place != Placement::More).map(|(id, _)| id).collect()
    }

    /// Escribe la lista otra vez y devuelve el foco a la herramienta que se ha tocado.
    fn populate(&self, focus: Option<&str>) {
        let (Some(bar), Some(list)) = (self.bar.upgrade(), self.list.upgrade()) else { return };
        let open = list.last_child().and_downcast::<adw::ExpanderRow>().is_some_and(|row| row.is_expanded());
        while let Some(child) = list.first_child() {
            list.remove(&child);
        }
        let more = adw::ExpanderRow::builder().title(text("In More Options")).build();
        let (mut place, mut any, mut focused) = (0, false, None);
        for tool in bar.groups[self.group].ordered().into_iter().filter(|tool| !tool.only) {
            let row = self.row(tool);
            if tool.placement.get() == Placement::More {
                more.add_row(&row);
                any = true;
                if focus == Some(tool.id) {
                    focused = Some(if open { row.upcast::<gtk::Widget>() } else { more.clone().upcast() });
                }
            } else {
                self.reorder(&row, tool.id, place);
                list.append(&row);
                place += 1;
                if focus == Some(tool.id) {
                    focused = Some(row.upcast());
                }
            }
        }
        more.set_visible(any);
        more.set_expanded(open);
        list.append(&more);
        if let Some(row) = focused {
            // La fila que se despliega no toma el foco: lo toma su cabecera.
            if !row.grab_focus() {
                row.child_focus(gtk::DirectionType::TabForward);
            }
        }
    }

    /// La herramienta y la elección de su sitio.
    fn row(&self, tool: &Tool) -> adw::ActionRow {
        let row = style::plain_row(&tool.label, "");
        row.set_focusable(true);
        let icon = gtk::Image::builder().pixel_size(16).build();
        if !tool.icon.is_empty() {
            icon.set_icon_name(Some(tool.icon));
        }
        row.add_prefix(&icon);
        // El mismo orden que PLACES.
        let choice = gtk::DropDown::from_strings(&[text("Always in the Toolbar"), text("If There Is Room"), text("In More Options")]);
        choice.set_valign(gtk::Align::Center);
        choice.set_selected(PLACES.iter().position(|(place, _)| *place == tool.placement.get()).unwrap_or(0) as u32);
        choice.update_property(&[gtk::accessible::Property::Label(&fill(text("Placement of {label}"), &[("label", &tool.label)]))]);
        row.add_suffix(&choice);
        let (section, id) = (self.clone(), tool.id);
        choice.connect_selected_notify(move |choice| {
            if let Some((place, _)) = PLACES.get(choice.selected() as usize) {
                section.place(id, *place);
            }
        });
        row
    }

    fn place(&self, id: &'static str, place: Placement) {
        let Some(bar) = self.bar.upgrade() else { return };
        let last = self.shown().last().copied();
        let Some(tool) = bar.tools().find(|tool| tool.id == id) else { return };
        let before = tool.placement.replace(place);
        if before == place {
            return;
        }
        if before == Placement::More
            && let Some(last) = last
        {
            // La que entra en la barra va detrás de las que ya están.
            let mut order = bar.groups[self.group].order.borrow_mut();
            let position = |order: &[usize], id: &str| order.iter().position(|index| bar.groups[self.group].tools[*index].id == id);
            if let Some(from) = position(&order, id) {
                let item = order.remove(from);
                let to = position(&order, last).map_or(order.len(), |last| last + 1);
                order.insert(to, item);
            }
        }
        bar.arranged();
        if before == Placement::More || place == Placement::More {
            self.later(id);
        }
    }

    /// Pone la herramienta en el sitio que ocupa ahora otra de la barra.
    fn move_to(&self, id: &'static str, place: usize) {
        let Some(bar) = self.bar.upgrade() else { return };
        let shown = self.shown();
        let Some(&target) = shown.get(place.min(shown.len().saturating_sub(1))) else { return };
        if target == id {
            return;
        }
        {
            let group = &bar.groups[self.group];
            let mut order = group.order.borrow_mut();
            let position = |id: &str| order.iter().position(|index| group.tools[*index].id == id);
            let (Some(from), Some(to)) = (position(id), position(target)) else { return };
            let item = order.remove(from);
            order.insert(to, item);
        }
        bar.arranged();
        self.later(id);
    }

    /// Las filas cambian cuando GTK ha terminado con la pulsación.
    fn later(&self, id: &'static str) {
        let section = self.clone();
        glib::idle_add_local_once(move || section.populate(Some(id)));
    }

    /// Cambiar el orden, arrastrando o con Alt y las flechas.
    fn reorder(&self, row: &adw::ActionRow, id: &'static str, place: usize) {
        let hint = text("Drag, or press Alt+Up or Alt+Down, to change the order");
        let handle = gtk::Image::builder().icon_name("list-drag-handle-symbolic").width_request(24).height_request(24).tooltip_text(hint).build();
        handle.set_cursor_from_name(Some("grab"));
        row.add_prefix(&handle);
        row.update_property(&[gtk::accessible::Property::Description(hint)]);
        let keys = gtk::EventControllerKey::new();
        let section = self.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            let to = match key {
                _ if !state.contains(gdk::ModifierType::ALT_MASK) => return glib::Propagation::Proceed,
                gdk::Key::Up | gdk::Key::KP_Up => place.checked_sub(1),
                gdk::Key::Down | gdk::Key::KP_Down => Some(place + 1),
                _ => return glib::Propagation::Proceed,
            };
            if let Some(to) = to {
                section.move_to(id, to);
            }
            glib::Propagation::Stop
        });
        row.add_controller(keys);

        // Es un cambio dentro de la lista: basta un gesto, y nada cambia hasta soltar.
        let drag = gtk::GestureDrag::builder().button(gdk::BUTTON_PRIMARY).propagation_phase(gtk::PropagationPhase::Capture).build();
        let start = Rc::new(Cell::new(None::<f64>));
        let (section, begin) = (self.clone(), start.clone());
        drag.connect_drag_begin(move |drag, _, y| {
            if let (Some(list), Some(handle)) = (section.list.upgrade(), drag.widget())
                && let Some(bounds) = handle.compute_bounds(&list)
            {
                begin.set(Some(f64::from(bounds.y()) + y));
                handle.set_cursor_from_name(Some("grabbing"));
                drag.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        let (section, moving) = (self.clone(), start.clone());
        drag.connect_drag_update(move |_, _, dy| {
            section.clear_marks();
            let row = section.under(moving.get(), dy);
            if let Some(row) = row.filter(|row| row.index() != place as i32) {
                row.add_css_class(if row.index() < place as i32 { "posy-drop-before" } else { "posy-drop-after" });
            }
        });
        let (section, ending) = (self.clone(), start.clone());
        drag.connect_drag_end(move |drag, _, dy| {
            let from = ending.take();
            section.clear_marks();
            if let Some(handle) = drag.widget() {
                handle.set_cursor_from_name(Some("grab"));
            }
            if let Some(row) = section.under(from, dy) {
                section.move_to(id, row.index() as usize);
            }
        });
        let section = self.clone();
        drag.connect_cancel(move |drag, _| {
            start.set(None);
            section.clear_marks();
            if let Some(handle) = drag.widget() {
                handle.set_cursor_from_name(Some("grab"));
            }
        });
        handle.add_controller(drag);
    }

    fn under(&self, start: Option<f64>, dy: f64) -> Option<gtk::ListBoxRow> {
        self.list.upgrade()?.row_at_y((start? + dy).round() as i32)
    }

    fn clear_marks(&self) {
        let first = self.list.upgrade().and_then(|list| list.first_child());
        for row in std::iter::successors(first, |row| row.next_sibling()) {
            row.remove_css_class("posy-drop-before");
            row.remove_css_class("posy-drop-after");
        }
    }
}
