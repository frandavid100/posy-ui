//! Revisión: comentarios, errores y correcciones en tarjetas, con un filtro por tipo.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::{gdk, gio, glib, prelude::*};

use crate::{
    i18n::{fill, text},
    keys,
    rows::{self, List, Rows},
    style,
};

/// Un tipo de hallazgo, con sus textos ya traducidos.
#[derive(Clone, Debug)]
pub struct Kind {
    /// En plural, para el filtro: «Comentarios».
    pub name: String,
    pub icon: &'static str,
    /// Lo que se ve cuando no hay ninguno, como «No hay comentarios», y qué hacer.
    pub none: (String, String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub author: String,
    /// La fecha, ya escrita.
    pub date: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finding {
    /// Lo que la app necesita para encontrarlo. No se puede repetir.
    pub id: String,
    /// Su tipo, contando desde cero en `set_kinds`.
    pub kind: usize,
    /// La palabra, el autor o el error.
    pub title: String,
    pub text: String,
    /// En gris: dónde está o qué se sugiere.
    pub detail: String,
    /// Por qué no se ha podido hacer lo que se pidió, como recuperar una celda bloqueada.
    pub problem: String,
    pub date: String,
    pub replies: Vec<Reply>,
    pub resolved: bool,
    pub can_reply: bool,
    /// Botones a la vista: clave y texto. Si van a cambiar algo, la app recibe la clave.
    pub actions: Vec<(&'static str, String)>,
    /// Lo mismo, dentro del menú ⋮.
    pub more: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Ir hasta ese sitio del documento.
    Go(String),
    /// Una de las claves de `actions` o `more`.
    Do(String, &'static str),
    /// Una de las claves de `set_all`.
    All(&'static str),
    Reply(String, String),
    /// Elegir una versión anterior para comparar.
    Compare,
    EndComparison,
}

pub struct Review {
    pub root: gtk::Box,
    /// Fijo bajo la lista: empezar o terminar la comparación.
    pub(crate) footer: gtk::Box,
    state: Rc<State>,
}

/// Todo lo que cambia el aspecto de una tarjeta.
#[derive(PartialEq)]
struct Shown {
    finding: Finding,
    /// El icono y el nombre de su tipo.
    kind: Option<(&'static str, String)>,
    /// Se le está escribiendo una respuesta.
    writing: bool,
}

type Run = RefCell<Option<Rc<dyn Fn(Act)>>>;

struct State {
    filter: gtk::DropDown,
    cards: gtk::Box,
    empty: gtk::Box,
    compare: gtk::Button,
    compared: gtk::Label,
    note: gtk::Label,
    all: gtk::Box,
    comparing: Cell<bool>,
    kinds: RefCell<Vec<Kind>>,
    findings: RefCell<Vec<Finding>>,
    rows: List<Shown>,
    /// La respuesta a medio escribir. Sobrevive a los cambios de la lista.
    draft: RefCell<Option<(String, gtk::TextBuffer)>>,
    filling: Cell<bool>,
    /// La tarjeta a la que hay que ir en cuanto tenga sitio.
    wanted: RefCell<Option<String>>,
    run: Run,
}

impl Review {
    pub(crate) fn new() -> Self {
        style::install();
        let filter = gtk::DropDown::builder().hexpand(true).css_classes(["flat", "posy-choice"]).build();
        filter.update_property(&[gtk::accessible::Property::Label(text("Review Filter"))]);
        let choices = gtk::Box::builder().css_classes(["posy-choices"]).build();
        choices.append(&filter);
        let cards = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["posy-cards"]).build();
        let empty = style::empty("", "");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let compared = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .max_width_chars(1)
            .css_classes(["dim-label", "posy-compared"])
            .visible(false)
            .build();
        let note = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).css_classes(["posy-compared"]).visible(false).build();
        let compare = gtk::Button::builder().hexpand(true).build();
        let footer = gtk::Box::builder().css_classes(["posy-add"]).visible(false).build();
        footer.append(&compare);
        root.append(&choices);
        root.append(&compared);
        root.append(&note);
        // Uno encima de otro: en 240 px no caben los dos nombres.
        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-all"]).visible(false).build();
        root.append(&all);
        root.append(&cards);
        root.append(&empty);
        let state = Rc::new(State {
            filter,
            rows: List::new(&cards, 12),
            cards,
            empty,
            compare,
            compared,
            note,
            all,
            comparing: Cell::default(),
            kinds: RefCell::default(),
            findings: RefCell::default(),
            draft: RefCell::default(),
            filling: Cell::default(),
            wanted: RefCell::default(),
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
        state.compare.connect_clicked(glib::clone!(
            #[weak]
            state,
            move |_| state.act(if state.comparing.get() { Act::EndComparison } else { Act::Compare })
        ));
        state.rebuild();
        let review = Self { root, footer, state };
        review.set_comparison(None);
        review
    }

    /// Los tipos del filtro. Si son los de antes y solo cambian sus textos, el filtro sigue como estaba.
    pub fn set_kinds(&self, kinds: Vec<Kind>) {
        let same = self.state.kinds.borrow().iter().map(|k| &k.name).eq(kinds.iter().map(|k| &k.name));
        if same {
            self.state.kinds.replace(kinds);
            return self.state.rebuild();
        }
        let names: Vec<&str> = std::iter::once(text("All")).chain(kinds.iter().map(|k| k.name.as_str())).collect();
        self.state.filling.set(true);
        self.state.filter.set_model(Some(&gtk::StringList::new(&names)));
        self.state.filling.set(false);
        self.state.kinds.replace(kinds);
        self.state.rebuild();
    }

    /// Lo que hay, en el orden del documento. Con lo mismo que antes no hace nada.
    pub fn set(&self, findings: Vec<Finding>) {
        if *self.state.findings.borrow() != findings {
            self.state.findings.replace(findings);
            self.state.rebuild();
        }
    }

    /// Enseña solo un tipo, o todos con `None`.
    pub fn set_filter(&self, kind: Option<usize>) {
        self.state.filter.set_selected(kind.map_or(0, |k| k as u32 + 1));
    }

    /// Abre el filtro a un tipo, si no se ve: con «Todos» no cambia nada.
    pub fn show_kind(&self, kind: usize) {
        if !matches!(self.state.filter.selected(), 0 | gtk::INVALID_LIST_POSITION) {
            self.set_filter(Some(kind));
        }
    }

    /// Lleva la vista y el foco a una tarjeta. Devuelve si está en la lista.
    pub(crate) fn reveal(&self, id: &str) -> bool {
        let Some(kind) = self.state.findings.borrow().iter().find(|f| f.id == id).map(|f| f.kind) else { return false };
        // Solo se cambia el filtro si la esconde.
        if !matches!(self.state.filter.selected(), 0 | gtk::INVALID_LIST_POSITION) && self.state.filter.selected() != kind as u32 + 1 {
            self.set_filter(Some(kind));
        }
        let waiting = self.state.wanted.replace(Some(id.into())).is_some();
        if waiting {
            return true;
        }
        let weak = Rc::downgrade(&self.state);
        let placed = Cell::new(false);
        // La lista se puede rehacer mientras tanto, y hasta el segundo paso los sitios son los de antes.
        self.root.add_tick_callback(move |root, _| {
            let Some(state) = weak.upgrade() else { return glib::ControlFlow::Break };
            if !root.is_mapped() || !placed.replace(true) {
                return glib::ControlFlow::Continue;
            }
            let id = state.wanted.borrow().clone();
            let Some(index) = state.rows.position(|shown| Some(&shown.finding.id) == id.as_ref()) else {
                state.wanted.replace(None);
                return glib::ControlFlow::Break;
            };
            // Con las de encima ya puestas, no se moverá.
            let Some(card) = state.rows.row(index).filter(|_| state.rows.settled(index)) else { return glib::ControlFlow::Continue };
            if card.height() == 0 {
                return glib::ControlFlow::Continue;
            }
            state.wanted.replace(None);
            card.child_focus(gtk::DirectionType::TabForward);
            let scroll = root.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>();
            if let Some((scroll, place)) = scroll.zip(card.compute_bounds(root)) {
                scroll.vadjustment().set_value(place.y().into());
            }
            glib::ControlFlow::Break
        });
        true
    }

    /// El nombre de la versión con la que se compara, o `None` si no se compara. Las diferencias
    /// son hallazgos como los demás.
    pub fn set_comparison(&self, with: Option<&str>) {
        self.state.comparing.set(with.is_some());
        let label = text(if with.is_some() { "End Comparison" } else { "Compare with an Earlier Version…" });
        let child = gtk::Label::builder().label(label).ellipsize(gtk::pango::EllipsizeMode::End).build();
        self.state.compare.set_child(Some(&child));
        self.state.compare.set_tooltip_text(Some(label));
        self.state.compared.set_visible(with.is_some());
        self.state.note.set_visible(with.is_some() && !self.state.note.label().is_empty());
        self.state.compared.set_label(&fill(text("Compared with “{name}”"), &[("name", with.unwrap_or_default())]));
    }

    /// Un aviso sobre la comparación, ya traducido, como que compara celda por celda. Se ve
    /// mientras se compara; `None` lo quita.
    pub fn set_comparison_note(&self, note: Option<&str>) {
        self.state.note.set_label(note.unwrap_or_default());
        self.state.note.set_visible(note.is_some() && self.state.comparing.get());
    }

    /// Botones para todas las diferencias a la vez, con su clave y su texto. Vacío, los quita.
    pub fn set_all(&self, actions: &[(&'static str, &str)]) {
        let focused = self.state.all.focus_child().is_some();
        while let Some(old) = self.state.all.first_child() {
            self.state.all.remove(&old);
        }
        for (key, name) in actions {
            let button = gtk::Button::builder().label(*name).can_shrink(true).build();
            self.state.connect(&button, Act::All(key));
            self.state.all.append(&button);
        }
        self.state.all.set_visible(!actions.is_empty());
        if focused {
            self.state.filter.grab_focus();
        }
    }

    /// Enseña el botón de comparar, en las apps que saben hacerlo.
    pub fn set_can_compare(&self, can: bool) {
        self.footer.set_visible(can);
    }

    pub fn connect_act(&self, run: impl Fn(Act) + 'static) {
        self.state.run.replace(Some(Rc::new(run)));
    }
}

impl State {
    fn act(&self, act: Act) {
        let run = self.run.borrow().clone();
        if let Some(run) = run {
            run(act);
        }
    }

    fn rebuild(self: &Rc<Self>) {
        let findings = self.findings.borrow();
        if self.draft.borrow().as_ref().is_some_and(|(id, _)| !findings.iter().any(|f| f.id == *id)) {
            self.draft.replace(None);
        }
        let kind = match self.filter.selected() {
            0 | gtk::INVALID_LIST_POSITION => None,
            n => Some(n as usize - 1),
        };
        let kinds = self.kinds.borrow();
        let draft = self.draft.borrow().as_ref().map(|(id, _)| id.clone());
        let shown = findings.iter().filter(|f| kind.is_none_or(|k| f.kind == k)).map(|f| Shown {
            finding: f.clone(),
            kind: kinds.get(f.kind).map(|k| (k.icon, k.name.clone())),
            writing: draft.as_ref() == Some(&f.id),
        });
        let shown: Vec<_> = shown.collect();
        drop((findings, kinds));
        let none = shown.is_empty();
        self.cards.set_visible(!none);
        self.empty.set_visible(none);
        let kinds = self.kinds.borrow();
        let (title, hint) = match kind.and_then(|k| kinds.get(k)) {
            Some(kind) => (kind.none.0.as_str(), kind.none.1.as_str()),
            None => (text("Nothing to Review"), ""),
        };
        style::set_empty(&self.empty, title, hint);
        rows::update(self, shown);
    }

    fn card(self: &Rc<Self>, Shown { finding, kind, .. }: &Shown) -> gtk::Box {
        let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["posy-finding"]).build();
        if finding.resolved {
            card.add_css_class("resolved");
        }
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if let Some((icon, name)) = kind {
            head.append(&gtk::Image::builder().icon_name(*icon).valign(gtk::Align::Start).margin_top(2).tooltip_text(name).build());
        }
        head.append(&words(&finding.title, &["heading"]));
        if !finding.date.is_empty() {
            head.append(&gtk::Label::builder().label(&finding.date).valign(gtk::Align::Start).css_classes(["caption", "dim-label"]).build());
        }
        // Todo el texto es un botón: pulsarlo lleva al sitio.
        let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
        body.append(&head);
        for (value, class) in [(&finding.text, None), (&finding.detail, Some("dim-label"))] {
            if !value.is_empty() {
                body.append(&words(value, class.as_slice()));
            }
        }
        if !finding.problem.is_empty() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            line.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").valign(gtk::Align::Start).margin_top(2).build());
            line.append(&words(&finding.problem, &[]));
            line.add_css_class("warning");
            body.append(&line);
        }
        if finding.resolved {
            body.append(&words(text("Resolved"), &["dim-label"]));
        }
        let go = gtk::Button::builder().child(&body).tooltip_text(text("Go to This Place")).css_classes(["flat", "posy-go"]).build();
        go.update_property(&[gtk::accessible::Property::Label(&[finding.title.as_str(), &finding.text, &finding.detail, &finding.problem].join(". "))]);
        self.connect(&go, Act::Go(finding.id.clone()));
        // Con botones propios, ⋮ va arriba: abajo solo hay opciones.
        let deciding = !finding.actions.is_empty();
        if deciding && !finding.more.is_empty() {
            let top = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            go.set_hexpand(true);
            let more = self.more(finding);
            more.set_valign(gtk::Align::Start);
            top.append(&go);
            top.append(&more);
            card.append(&top);
        } else {
            card.append(&go);
        }
        for reply in &finding.replies {
            card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            let block = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["posy-reply"]).build();
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            head.append(&words(&reply.author, &["heading"]));
            head.append(&gtk::Label::builder().label(&reply.date).valign(gtk::Align::Start).css_classes(["caption", "dim-label"]).build());
            block.append(&head);
            block.append(&words(&reply.text, &[]));
            card.append(&block);
        }

        let line = gtk::Box::builder().spacing(6).css_classes(["posy-acts"]).build();
        let writing = self.draft.borrow().as_ref().filter(|(id, _)| *id == finding.id).map(|(_, buffer)| buffer.clone());
        if finding.can_reply {
            let reply = gtk::Button::builder().label(text("Reply")).css_classes(["flat"]).visible(writing.is_none()).build();
            let id = finding.id.clone();
            reply.connect_clicked(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |_| {
                    state.draft.replace(Some((id.clone(), gtk::TextBuffer::new(None))));
                    state.rebuild();
                }
            ));
            line.append(&reply);
        }
        if !deciding && !finding.more.is_empty() {
            line.append(&gtk::Box::builder().hexpand(true).build());
            line.append(&self.more(finding));
        }
        if line.first_child().is_some() {
            card.append(&line);
        }
        if let Some(buffer) = writing {
            card.append(&self.composer(&finding.id, &buffer));
        }
        if deciding {
            // Como en las correcciones de Leaf: se reparten la línea.
            let line = gtk::Box::builder().spacing(6).homogeneous(true).css_classes(["posy-acts"]).build();
            for (key, name) in &finding.actions {
                let button = gtk::Button::builder().label(name).can_shrink(true).build();
                self.connect(&button, Act::Do(finding.id.clone(), key));
                line.append(&button);
            }
            card.append(&line);
        }
        card
    }

    fn connect(self: &Rc<Self>, button: &gtk::Button, act: Act) {
        button.connect_clicked(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_| state.act(act.clone())
        ));
    }

    fn more(self: &Rc<Self>, finding: &Finding) -> gtk::MenuButton {
        let menu = gio::Menu::new();
        let group = gio::SimpleActionGroup::new();
        for (key, name) in &finding.more {
            menu.append(Some(name), Some(&format!("finding.{key}")));
            let action = gio::SimpleAction::new(key, None);
            let act = Act::Do(finding.id.clone(), key);
            action.connect_activate(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |_, _| state.act(act.clone())
            ));
            group.add_action(&action);
        }
        let button = gtk::MenuButton::builder().icon_name("view-more-symbolic").menu_model(&menu).tooltip_text(text("More Options")).css_classes(["flat"]).build();
        button.insert_action_group("finding", Some(&group));
        button
    }

    /// Donde se escribe la respuesta. Ctrl+Intro la envía y Escape la quita.
    fn composer(self: &Rc<Self>, id: &str, buffer: &gtk::TextBuffer) -> gtk::Box {
        let view =
            gtk::TextView::builder().buffer(buffer).wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).left_margin(6).right_margin(6).top_margin(6).bottom_margin(6).build();
        view.update_property(&[gtk::accessible::Property::Label(text("Reply"))]);
        let scroll = gtk::ScrolledWindow::builder().child(&view).hscrollbar_policy(gtk::PolicyType::Never).min_content_height(72).css_classes(["frame"]).build();
        let cancel = gtk::Button::with_label(text("Cancel"));
        let send = gtk::Button::builder().label(text("Reply")).css_classes(["suggested-action"]).build();
        let filled = |buffer: &gtk::TextBuffer| !buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).trim().is_empty();
        send.set_sensitive(filled(buffer));
        buffer.connect_changed(glib::clone!(
            #[weak]
            send,
            move |buffer| send.set_sensitive(filled(buffer))
        ));
        cancel.connect_clicked(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_| {
                state.draft.replace(None);
                state.rebuild();
            }
        ));
        let id = id.to_string();
        send.connect_clicked(glib::clone!(
            #[weak(rename_to = state)]
            self,
            #[weak]
            buffer,
            move |_| {
                let reply = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).trim().to_string();
                state.draft.replace(None);
                state.act(Act::Reply(id.clone(), reply));
                state.rebuild();
            }
        ));
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            send,
            #[weak]
            cancel,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, state| {
                match key {
                    gdk::Key::Escape => cancel.emit_clicked(),
                    gdk::Key::Return | gdk::Key::KP_Enter if state.contains(keys::COMMAND) => {
                        if send.is_sensitive() {
                            send.emit_clicked();
                        }
                    }
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            }
        ));
        view.add_controller(keys);
        let line = gtk::Box::builder().spacing(6).halign(gtk::Align::End).build();
        line.append(&cancel);
        line.append(&send);
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-composer"]).build();
        root.append(&scroll);
        root.append(&line);
        glib::idle_add_local_once(glib::clone!(
            #[weak]
            view,
            move || {
                view.grab_focus();
            }
        ));
        root
    }
}

impl Rows for State {
    type Item = Shown;

    fn rows(&self) -> &List<Shown> {
        &self.rows
    }

    fn key(shown: &Shown) -> String {
        shown.finding.id.clone()
    }

    fn build(self: &Rc<Self>, shown: &Shown) -> gtk::Widget {
        self.card(shown).upcast()
    }

    fn refocus(&self, card: Option<&gtk::Widget>) {
        match card {
            Some(card) => card.child_focus(gtk::DirectionType::TabForward),
            None => self.filter.grab_focus(),
        };
    }
}

/// Un texto que ocupa el ancho del panel y nunca lo ensancha.
fn words(value: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(value).xalign(0.0).hexpand(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).css_classes(classes).build()
}
