//! Buscar y reemplazar en el panel, con la lista de los sitios donde aparece el texto.
//!
//! La app busca y reemplaza con su motor: la pieza le pide los resultados cuando hacen falta.
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    time::Duration,
};

use gtk::{glib, prelude::*};

use crate::{
    access,
    i18n::{fill, text},
    icons,
    rows::{self, List, Rows},
    style,
};

/// Más filas no ayudan a encontrar nada y tardan en dibujarse.
const SHOWN: usize = 300;
const REPLACE: &str = "edit-find-replace-symbolic";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub match_case: bool,
    /// Palabras o celdas completas, según la app.
    pub whole: bool,
    /// El número del ámbito elegido, de los que dio la app.
    pub scope: usize,
    /// Están a la vista los botones de reemplazar.
    pub replacing: bool,
}

/// Un sitio donde aparece el texto.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hit {
    /// El párrafo o la celda entera.
    pub text: String,
    /// Lo encontrado, en bytes de `text`. Vacío, no se resalta nada.
    pub range: Range<usize>,
    /// Corto, a la derecha: «3» o «C5».
    pub place: String,
    /// Qué es `place`: «Diapositiva 3».
    pub place_name: String,
    /// Un icono con su nombre, para algo que no está a la vista, como las notas del orador.
    pub icon: Option<(&'static str, String)>,
    /// Los resultados seguidos del mismo grupo van bajo su nombre, como los de una hoja.
    pub group: String,
}

/// Los números son los de la lista que dio la app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Go(usize),
    /// El resultado y el texto nuevo.
    Replace(usize, String),
    ReplaceAll(String),
    /// Se ha pulsado Escape.
    Close,
}

pub struct Search {
    pub root: gtk::Box,
    pub entry: gtk::SearchEntry,
    state: Rc<State>,
}

type Run<T> = RefCell<Option<Rc<dyn Fn(T)>>>;

struct State {
    root: gtk::Box,
    entry: gtk::SearchEntry,
    replacement: gtk::Entry,
    replacing: gtk::CheckButton,
    case: gtk::CheckButton,
    whole: gtk::CheckButton,
    scope: gtk::DropDown,
    all: gtk::Button,
    list: gtk::ListBox,
    status: gtk::Box,
    place: String,
    hits: RefCell<Vec<Hit>>,
    /// Cada resultado de la lista, y si lleva el botón de reemplazar.
    rows: List<(Hit, bool)>,
    /// La última búsqueda pedida.
    asked: RefCell<Option<Query>>,
    /// El último resultado visitado.
    current: Cell<Option<usize>>,
    /// El que se acaba de reemplazar: al llegar la lista nueva se va al que ocupa su sitio.
    replaced: Cell<Option<usize>>,
    waiting: Cell<bool>,
    find: Run<Query>,
    act: Run<Act>,
}

impl Search {
    /// `place` es «Buscar en la presentación» o «Buscar en el libro»; `whole`, «Palabras completas»
    /// o «Celdas completas»; `scopes`, dónde se puede buscar, o nada si es siempre en todo.
    pub fn new(place: &str, whole: &str, scopes: &[&str]) -> Self {
        style::install();
        let name = |widget: &gtk::Widget, name: &str| widget.update_property(&[gtk::accessible::Property::Label(name)]);
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-search"]).build();

        let entry = gtk::SearchEntry::builder().placeholder_text(place).width_chars(1).hexpand(true).build();
        name(entry.upcast_ref(), place);
        let options = gtk::MenuButton::builder()
            .icon_name(icons::SEARCH_OPTIONS)
            .tooltip_text(text("Search Options"))
            .halign(gtk::Align::End)
            .valign(gtk::Align::Center)
            .css_classes(["flat", "posy-search-options"])
            .build();
        name(options.upcast_ref(), text("Search Options"));
        let field = gtk::Overlay::builder().child(&entry).build();
        field.add_overlay(&options);
        let check = gtk::CheckButton::with_label;
        let (replacing, case, whole) = (check(text("Replace")), check(text("Case Sensitive")), check(whole));
        let choices = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["posy-checks"]).build();
        [&replacing, &case, &whole].into_iter().for_each(|choice| choices.append(choice));
        let scope = gtk::DropDown::from_strings(scopes);
        name(scope.upcast_ref(), text("Search In"));
        if !scopes.is_empty() {
            choices.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            choices.append(&scope);
        }
        options.set_popover(Some(&gtk::Popover::builder().child(&choices).build()));

        let replacement = gtk::Entry::builder().placeholder_text(text("Replace With")).width_chars(1).hexpand(true).build();
        name(replacement.upcast_ref(), text("Replace With"));
        let all = icon_button(text("Replace All Matches"));
        let line = gtk::Box::builder().spacing(4).build();
        line.append(&replacement);
        line.append(&all);
        replacing.bind_property("active", &line, "visible").sync_create().build();
        let fields = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-fields"]).build();
        fields.append(&field);
        fields.append(&line);
        root.append(&fields);

        let status = style::empty("", "");
        root.append(&status);
        let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
        name(list.upcast_ref(), text("Results"));
        access::one_stop(&list);
        root.append(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());

        let state = Rc::new(State {
            root: root.clone(),
            entry: entry.clone(),
            replacement,
            replacing,
            case,
            whole,
            scope,
            all,
            rows: List::new(&list, 40),
            list,
            status,
            place: place.into(),
            hits: RefCell::default(),
            asked: RefCell::default(),
            current: Cell::default(),
            replaced: Cell::default(),
            waiting: Cell::default(),
            find: RefCell::default(),
            act: RefCell::default(),
        });
        state.connect();
        state.fill();
        Self { root, entry, state }
    }

    /// Pide los resultados, que la app devuelve con `set`, en el momento o más tarde.
    pub fn connect_find(&self, run: impl Fn(Query) + 'static) {
        self.state.find.replace(Some(Rc::new(run)));
    }

    pub fn connect_act(&self, run: impl Fn(Act) + 'static) {
        self.state.act.replace(Some(Rc::new(run)));
    }

    /// Los resultados de la última búsqueda pedida.
    pub fn set(&self, hits: Vec<Hit>) {
        self.state.set(hits);
    }

    /// Lo que hay que buscar ahora.
    pub fn query(&self) -> Query {
        self.state.query()
    }

    /// Para Ctrl+F, y con `replace` para Ctrl+H: el panel ya tiene que mostrar la búsqueda.
    pub fn start(&self, replace: bool) {
        if replace {
            self.state.replacing.set_active(true);
        }
        self.entry.grab_focus();
        self.entry.select_region(0, -1);
    }

    /// Hay que llamarla en cada cambio del documento. Solo busca si se está viendo, y no más de una
    /// vez en poco tiempo.
    pub fn refresh(&self) {
        let state = &self.state;
        if !state.root.is_mapped() || state.waiting.replace(true) {
            return;
        }
        let weak = Rc::downgrade(state);
        glib::timeout_add_local_once(Duration::from_millis(160), move || {
            if let Some(state) = weak.upgrade() {
                state.waiting.set(false);
                if state.root.is_mapped() {
                    state.ask();
                }
            }
        });
    }

    /// Va al resultado siguiente o al anterior, y del último vuelve al primero.
    pub fn step(&self, forward: bool) {
        self.state.step(forward);
    }
}

impl State {
    fn connect(self: &Rc<Self>) {
        let on = |run: fn(&Rc<Self>)| {
            let weak = Rc::downgrade(self);
            move || {
                if let Some(state) = weak.upgrade() {
                    run(&state);
                }
            }
        };
        let changed = |state: &Rc<Self>| {
            if state.root.is_mapped() {
                state.ask();
            }
        };
        // Al volver a la búsqueda, el documento puede ser otro.
        let run = on(|state| state.ask());
        self.root.connect_map(move |_| run());
        let run = on(changed);
        self.entry.connect_search_changed(move |_| run());
        for choice in [&self.replacing, &self.case, &self.whole] {
            let run = on(changed);
            choice.connect_toggled(move |_| run());
        }
        let run = on(changed);
        self.scope.connect_selected_notify(move |_| run());
        let run = on(|state| state.step(true));
        self.entry.connect_activate(move |_| run());
        let run = on(|state| state.step(false));
        self.entry.connect_previous_match(move |_| run());
        let run = on(|state| state.step(true));
        self.entry.connect_next_match(move |_| run());
        let run = on(|state| state.tell(Act::Close));
        self.entry.connect_stop_search(move |_| run());
        let run = on(|state| state.tell(Act::ReplaceAll(state.replacement.text().into())));
        self.all.connect_clicked(move |_| run());
        self.list.connect_row_activated(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_, row| {
                if let Some(index) = state.rows.index(row) {
                    state.visit(index);
                }
            }
        ));
        let weak = Rc::downgrade(self);
        self.list.set_header_func(move |row, before| {
            let Some(state) = weak.upgrade() else { return };
            let group = |row: &gtk::ListBoxRow| state.rows.index(row).and_then(|index| state.rows.with(index, |(hit, _)| hit.group.clone())).unwrap_or_default();
            let name = group(row);
            let new = !name.is_empty() && before.is_none_or(|before| group(before) != name);
            let header = || gtk::Label::builder().label(&name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading", "posy-group"]).build();
            row.set_header(new.then(header).as_ref());
        });
    }

    fn query(&self) -> Query {
        Query {
            text: self.entry.text().into(),
            match_case: self.case.is_active(),
            whole: self.whole.is_active(),
            scope: self.scope.selected_item().map_or(0, |_| self.scope.selected() as usize),
            replacing: self.replacing.is_active(),
        }
    }

    fn ask(self: &Rc<Self>) {
        let query = self.query();
        let same = |old: &Query| Query { replacing: query.replacing, ..old.clone() } == query;
        if !self.asked.borrow().as_ref().is_some_and(same) {
            self.current.set(None);
            self.replaced.set(None);
        }
        self.asked.replace(Some(query.clone()));
        let run = self.find.borrow().clone();
        match run {
            Some(run) if !query.text.is_empty() => run(query),
            _ => self.set(vec![]),
        }
    }

    fn set(self: &Rc<Self>, hits: Vec<Hit>) {
        let new = *self.hits.borrow() != hits;
        if new {
            self.hits.replace(hits);
        }
        self.fill();
        // La lista cambia sin que nadie salga de la casilla: hay que decirlo.
        if !self.entry.text().is_empty() && (new || self.hits.borrow().is_empty()) {
            let total = self.hits.borrow().len();
            let found = match total {
                0 => text("No Results Found").into(),
                1 => text("1 result").into(),
                _ => fill(text("{count} results"), &[("count", &total.to_string())]),
            };
            access::announce(&self.entry, &found);
        }
        let count = self.count();
        if let Some(index) = self.replaced.take().filter(|_| count > 0) {
            self.visit(index.min(count - 1));
        }
    }

    /// Los resultados que están en la lista.
    fn count(&self) -> usize {
        self.hits.borrow().len().min(SHOWN)
    }

    fn fill(self: &Rc<Self>) {
        // El botón de reemplazar de cada fila depende de la opción, no solo de los resultados.
        let replacing = self.replacing.is_active();
        let rows: Vec<_> = self.hits.borrow().iter().take(SHOWN).map(|hit| (hit.clone(), replacing)).collect();
        self.all.set_sensitive(!rows.is_empty());
        self.explain();
        rows::update(self, rows);
    }

    fn explain(&self) {
        let total = self.hits.borrow().len();
        let more;
        let (title, hint) = if total > SHOWN {
            more = fill(text("{count} results. The first {shown} are listed."), &[("count", &total.to_string()), ("shown", &SHOWN.to_string())]);
            ("", more.as_str())
        } else if self.entry.text().is_empty() {
            (self.place.as_str(), text("Every place where the text appears is listed here"))
        } else {
            (text("No Results Found"), text("Try a different search"))
        };
        style::set_empty(&self.status, title, hint);
        self.status.set_visible(total == 0 || total > SHOWN);
    }

    fn row(self: &Rc<Self>, hit: &Hit, replacing: bool) -> gtk::ListBoxRow {
        let line = gtk::Box::builder().spacing(6).build();
        let snippet = gtk::Label::builder().xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).build();
        snippet.set_markup(&markup(hit));
        snippet.set_tooltip_text(Some(&hit.text));
        line.append(&snippet);
        if let Some((icon, name)) = &hit.icon {
            line.append(&gtk::Image::builder().icon_name(*icon).tooltip_text(name).css_classes(["dim-label"]).build());
        }
        let place = gtk::Label::builder().label(&hit.place).css_classes(["dim-label", "numeric"]).build();
        if !hit.place_name.is_empty() {
            place.set_tooltip_text(Some(&hit.place_name));
        }
        line.append(&place);
        let row = gtk::ListBoxRow::new();
        if replacing {
            let button = icon_button(text("Replace This Match"));
            button.connect_clicked(glib::clone!(
                #[weak(rename_to = state)]
                self,
                #[weak]
                row,
                move |_| {
                    let Some(index) = state.rows.index(&row) else { return };
                    state.replaced.set(Some(index));
                    state.current.set(Some(index));
                    state.tell(Act::Replace(index, state.replacement.text().into()));
                }
            ));
            line.append(&button);
        }
        row.set_child(Some(&line));
        row
    }

    fn step(self: &Rc<Self>, forward: bool) {
        // Intro puede llegar antes de que el campo avise de lo último escrito.
        if self.asked.borrow().as_ref() != Some(&self.query()) {
            self.ask();
        }
        let count = self.count();
        if count > 0 {
            self.visit(match self.current.get() {
                Some(index) if forward => (index + 1) % count,
                Some(index) => (index + count - 1) % count,
                None if forward => 0,
                None => count - 1,
            });
        }
    }

    fn visit(self: &Rc<Self>, index: usize) {
        self.current.set(Some(index));
        let row = rows::reach(self, index).and_downcast::<gtk::ListBoxRow>();
        self.list.select_row(row.as_ref());
        if let Some(row) = row {
            self.reveal(&row);
        }
        self.tell(Act::Go(index));
    }

    /// Desplaza la lista hasta la fila sin quitarle el foco al campo.
    fn reveal(&self, row: &gtk::ListBoxRow) {
        let list = self.list.clone();
        let show = move |row: &gtk::ListBoxRow| {
            let Some((view, adjustment)) = list.parent().zip(list.adjustment()) else { return };
            if let Some(place) = row.compute_bounds(&view) {
                // Con el margen de la lista, para no cortar el borde.
                let top = adjustment.value() + f64::from(place.y());
                adjustment.clamp_page(top - 6.0, top + f64::from(place.height()) + 6.0);
            }
        };
        if row.height() > 0 {
            return show(row);
        }
        // Una fila recién puesta todavía no tiene sitio.
        row.add_tick_callback(move |row, _| {
            if row.height() == 0 {
                return glib::ControlFlow::Continue;
            }
            show(row);
            glib::ControlFlow::Break
        });
    }

    fn tell(&self, act: Act) {
        // Fuera del préstamo: la app puede cambiar los resultados desde aquí.
        let run = self.act.borrow().clone();
        if let Some(run) = run {
            run(act);
        }
    }
}

impl Rows for State {
    type Item = (Hit, bool);

    fn rows(&self) -> &List<(Hit, bool)> {
        &self.rows
    }

    /// El sitio y el texto: al escribir otra letra, la fila de antes sigue valiendo.
    fn key((hit, _): &(Hit, bool)) -> String {
        [hit.group.as_str(), &hit.place, &hit.place_name, &hit.text].join("\n")
    }

    fn build(self: &Rc<Self>, (hit, replacing): &(Hit, bool)) -> gtk::Widget {
        self.row(hit, *replacing).upcast()
    }

    fn filled(&self) {
        let row = self.current.get().and_then(|index| self.rows.row(index)).and_downcast::<gtk::ListBoxRow>();
        if self.list.selected_row() != row {
            self.list.select_row(row.as_ref());
        }
    }

    // Sin el foco en ninguna fila, las teclas irían a otro sitio.
    fn refocus(&self, row: Option<&gtk::Widget>) {
        row.unwrap_or(self.entry.upcast_ref()).grab_focus();
    }
}

fn icon_button(name: &str) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(REPLACE).tooltip_text(name).valign(gtk::Align::Center).css_classes(["flat", "posy-replace"]).build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button
}

/// Lo encontrado en negrita y con poco delante, para que se vea en un panel estrecho.
fn markup(hit: &Hit) -> String {
    let escape = |part: &str| glib::markup_escape_text(&part.replace(['\n', '\r', '\t', '\u{b}'], " ")).to_string();
    let Range { start, end } = hit.range.clone();
    let (Some(before), Some(found), Some(after)) = (hit.text.get(..start), hit.text.get(start..end), hit.text.get(end..)) else {
        return escape(&hit.text);
    };
    let from = before.char_indices().rev().nth(7).map_or(0, |(at, _)| at);
    format!("{}{}<b>{}</b>{}", if from > 0 { "…" } else { "" }, escape(&before[from..]), escape(found), escape(after))
}

/// Dónde está `what` por primera vez en `text`, para los motores que solo dicen en qué celda.
pub fn first(text: &str, what: &str, match_case: bool) -> Option<Range<usize>> {
    let starts = text.char_indices().map(|(at, _)| at);
    if what.is_empty() {
        return None;
    }
    starts.into_iter().find_map(|start| {
        let mut chars = text[start..].char_indices().map(|(at, c)| (start + at + c.len_utf8(), c));
        let mut end = start;
        for wanted in what.chars() {
            let (after, c) = chars.next()?;
            if c != wanted && (match_case || !c.to_lowercase().eq(wanted.to_lowercase())) {
                return None;
            }
            end = after;
        }
        Some(start..end)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_text() {
        assert_eq!(first("El ÁRBOL y el árbol", "árbol", false), Some(3..9));
        assert_eq!(first("El ÁRBOL y el árbol", "árbol", true), Some(15..21));
        assert_eq!(first("abono", "abonos", false), None);
        assert_eq!(first("abono", "", false), None);
        let hit = |text: &str, range| markup(&Hit { text: text.into(), range, ..Default::default() });
        assert_eq!(hit("Un jardín & más", 3..10), "Un <b>jardín</b> &amp; más");
        assert_eq!(hit("Flores para el jardín", 15..22), "…para el <b>jardín</b>");
        assert_eq!(hit("día", 0..2), "día", "un corte a media letra no se resalta");
    }
}
