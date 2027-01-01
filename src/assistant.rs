//! El asistente: una conversación en el panel lateral, con los cambios que propone para el documento.
//!
//! La pieza no se conecta a nada. La app manda lo escrito al servicio elegido, con `posy-ai`, y va
//! dando aquí lo que llega. Nada cambia en el documento hasta que se acepta.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gtk::{gdk, glib, prelude::*};

use crate::{i18n::text, markdown, style};

/// Un cambio en el documento que espera respuesta.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proposal {
    /// Lo que la app necesita para encontrarlo. No se puede repetir.
    pub id: String,
    /// «Nuevo texto», «3 celdas».
    pub title: String,
    pub text: String,
    /// En gris: dónde está.
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Accepted,
    Discarded,
    /// El documento ha cambiado y ya no se puede aplicar.
    Outdated,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Lo escrito y el número de lo elegido arriba.
    Send(String, usize),
    /// Una de las sugerencias, por su número, y lo elegido arriba.
    Suggestion(usize, usize),
    Stop,
    /// Empezar otra conversación. La pieza ya se ha vaciado.
    New,
    /// Repetir lo último, después de un error.
    Retry,
    /// Ver el cambio en el documento.
    Go(String),
    Accept(String),
    Discard(String),
}

pub struct Assistant {
    pub root: gtk::Box,
    state: Rc<State>,
}

type Run = RefCell<Option<Rc<dyn Fn(Act)>>>;

struct State {
    scope: gtk::DropDown,
    fresh: gtk::Button,
    empty: gtk::Box,
    ideas: gtk::Box,
    talk: gtk::Box,
    scroll: gtk::ScrolledWindow,
    view: gtk::TextView,
    hint: gtk::Label,
    send: gtk::Button,
    /// La respuesta que está llegando: su sitio y lo que lleva escrito.
    reply: RefCell<Option<(gtk::Box, String)>>,
    drawing: Cell<bool>,
    /// El final está a la vista: lo que llegue no lo tapa.
    following: Cell<bool>,
    cards: RefCell<Vec<(String, gtk::Box, gtk::Box)>>,
    problem: RefCell<Option<gtk::Box>>,
    run: Run,
}

impl Assistant {
    /// `scopes` es lo que se puede enviar, ya traducido: «Selección» y «Documento».
    /// Cortos: comparten línea con el botón de conversación nueva, en 240 píxeles. Sin ninguno, la app
    /// pone lo que va encima: el asistente habla siempre de lo mismo.
    pub fn new(scopes: &[&str]) -> Self {
        style::install();
        let name = |widget: &gtk::Widget, name: &str| widget.update_property(&[gtk::accessible::Property::Label(name)]);
        let column = |spacing| gtk::Box::new(gtk::Orientation::Vertical, spacing);

        let scope = gtk::DropDown::from_strings(scopes);
        scope.set_hexpand(true);
        scope.set_css_classes(&["flat", "posy-choice"]);
        name(scope.upcast_ref(), text("What the Assistant Reads"));
        let fresh = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(text("New Conversation")).sensitive(false).css_classes(["flat"]).build();
        let choices = gtk::Box::builder().spacing(6).css_classes(["posy-choices"]).build();
        choices.append(&scope);
        choices.append(&fresh);
        choices.set_visible(!scopes.is_empty());

        let empty = style::empty("", "");
        let ideas = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-ideas"]).build();
        let talk = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).css_classes(["posy-chat"]).build();
        let page = column(0);
        page.append(&empty);
        page.append(&ideas);
        page.append(&talk);
        let scroll = gtk::ScrolledWindow::builder().child(&page).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();

        let Writer { root: write, view, hint, send } = Writer::new();

        let root = column(0);
        root.append(&choices);
        root.append(&scroll);
        root.append(&write);
        let state = Rc::new(State {
            scope,
            fresh,
            empty,
            ideas,
            talk,
            scroll,
            view,
            hint,
            send,
            reply: RefCell::default(),
            drawing: Cell::default(),
            following: Cell::new(true),
            cards: RefCell::default(),
            problem: RefCell::default(),
            run: RefCell::default(),
        });
        state.connect();
        state.sync();
        Self { root, state }
    }

    pub fn connect_act(&self, run: impl Fn(Act) + 'static) {
        self.state.run.replace(Some(Rc::new(run)));
    }

    /// Lo que se lee antes de empezar: adónde va lo que se envía.
    pub fn set_notice(&self, notice: &str) {
        style::set_empty(&self.state.empty, "", notice);
    }

    /// Lo que se ve en el campo vacío, como «Pide un cambio o pregunta».
    pub fn set_hint(&self, hint: &str) {
        show_hint(&self.state.view, &self.state.hint, hint);
    }

    /// Lo que más se pide, a un toque. Solo se ve antes de empezar.
    pub fn set_suggestions(&self, names: &[&str]) {
        let state = &self.state;
        while let Some(old) = state.ideas.first_child() {
            state.ideas.remove(&old);
        }
        for (i, name) in names.iter().enumerate() {
            let button = gtk::Button::with_label(name);
            button.connect_clicked(glib::clone!(
                #[weak]
                state,
                move |_| state.act(Act::Suggestion(i, state.scope()))
            ));
            state.ideas.append(&button);
        }
    }

    /// Qué se envía. La app lo cambia al seleccionar algo o al quitar la selección.
    pub fn set_scope(&self, scope: usize) {
        self.state.scope.set_selected(scope as u32);
    }

    pub fn scope(&self) -> usize {
        self.state.scope()
    }

    /// Lo que ha dicho el usuario. La pieza no lo añade sola: una sugerencia puede enviar otro texto.
    pub fn say(&self, said: &str) {
        let label = gtk::Label::builder()
            .label(said)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .halign(gtk::Align::End)
            .selectable(true)
            .css_classes(["posy-said"])
            .build();
        self.state.following.set(true);
        self.state.add(&label);
    }

    /// Empieza una respuesta. Hasta `finish`, el botón de enviar es el de parar.
    pub fn start(&self) {
        let state = &self.state;
        state.finish();
        // Con «Reintentar» se va el botón que tenía el foco.
        let retrying = state.problem.borrow().as_ref().is_some_and(|card| card.focus_child().is_some());
        state.clear_problem();
        if retrying {
            state.view.grab_focus();
        }
        let place = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).halign(gtk::Align::Start).css_classes(["posy-answer"]).build();
        // Uno nuevo cada vez: al volver a ponerlo, el de antes puede quedarse quieto.
        place.append(&gtk::Spinner::builder().spinning(true).halign(gtk::Align::Start).build());
        state.add(&place);
        state.reply.replace(Some((place, String::new())));
        state.sync();
    }

    /// Lo siguiente de la respuesta. Se dibuja como mucho unas pocas veces por segundo.
    pub fn append(&self, more: &str) {
        let state = &self.state;
        match state.reply.borrow_mut().as_mut() {
            Some((_, text)) => text.push_str(more),
            None => return,
        }
        if !state.drawing.replace(true) {
            let weak = Rc::downgrade(state);
            glib::timeout_add_local_once(Duration::from_millis(80), move || {
                if let Some(state) = weak.upgrade() {
                    state.draw();
                }
            });
        }
    }

    pub fn finish(&self) {
        self.state.finish();
        self.state.sync();
    }

    /// Termina la respuesta con un aviso. Lo que ya había llegado se queda.
    pub fn fail(&self, problem: &str, retry: bool) {
        let state = &self.state;
        state.finish();
        state.clear_problem();
        let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-finding"]).build();
        let line = gtk::Box::builder().spacing(6).css_classes(["posy-decided"]).build();
        line.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").valign(gtk::Align::Start).margin_top(2).css_classes(["warning"]).build());
        line.append(&words(problem, &[]));
        card.append(&line);
        if retry {
            let button = gtk::Button::with_label(text("Try Again"));
            state.on_click(&button, Act::Retry);
            card.append(&button);
        }
        state.add(&card);
        state.problem.replace(Some(card));
        state.sync();
    }

    /// Un cambio en el documento, con sus dos botones. La app ya lo enseña allí.
    pub fn propose(&self, proposal: &Proposal) {
        let state = &self.state;
        let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-proposal"]).build();
        let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        head.append(&gtk::Image::builder().icon_name("document-edit-symbolic").valign(gtk::Align::Start).margin_top(2).build());
        head.append(&words(&proposal.title, &["heading"]));
        body.append(&head);
        for (value, class) in [(&proposal.text, None), (&proposal.detail, Some("dim-label"))] {
            if !value.is_empty() {
                body.append(&words(value, class.as_slice()));
            }
        }
        let go = gtk::Button::builder().child(&body).tooltip_text(text("Go to This Place")).css_classes(["flat", "posy-go"]).build();
        go.update_property(&[gtk::accessible::Property::Label(&[proposal.title.as_str(), &proposal.text, &proposal.detail].join(". "))]);
        state.on_click(&go, Act::Go(proposal.id.clone()));
        card.append(&go);
        // Una debajo de otra: en el ancho del panel no caben en fila en todos los idiomas.
        let line = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-options"]).build();
        for (name, class, act) in [(text("Accept"), "suggested", Act::Accept(proposal.id.clone())), (text("Reject"), "plain", Act::Discard(proposal.id.clone()))] {
            let button = gtk::Button::builder().child(&words(name, &[])).css_classes(["flat", class]).build();
            state.on_click(&button, act);
            line.append(&button);
        }
        card.append(&line);
        state.add(&card);
        state.cards.borrow_mut().push((proposal.id.clone(), card, line));
    }

    /// Quita los botones de ese cambio y dice qué se hizo con él. Con deshacer, la app puede volver a
    /// poner `None`.
    pub fn decide(&self, id: &str, decision: Option<Decision>) {
        let cards = self.state.cards.borrow();
        let Some((_, card, line)) = cards.iter().find(|(old, _, _)| old == id) else { return };
        while let Some(old) = line.next_sibling() {
            card.remove(&old);
        }
        // Si no, el foco se iría del panel.
        if decision.is_some() && line.focus_child().is_some() {
            self.state.view.grab_focus();
        }
        line.set_visible(decision.is_none());
        if let Some(decision) = decision {
            let (icon, name) = match decision {
                Decision::Accepted => ("object-select-symbolic", text("Accepted")),
                Decision::Discarded => ("edit-undo-symbolic", text("Rejected")),
                Decision::Outdated => ("dialog-warning-symbolic", text("The document has changed")),
            };
            let done = gtk::Box::builder().spacing(6).css_classes(["posy-decided", "dim-label"]).build();
            done.append(&gtk::Image::from_icon_name(icon));
            done.append(&words(name, &[]));
            card.append(&done);
        }
    }

    /// Vacía la conversación, como al cambiar de servicio.
    pub fn clear(&self) {
        self.state.clear();
    }

    /// El panel ya tiene que mostrar el asistente.
    pub fn focus(&self) {
        self.state.view.grab_focus();
    }
}

impl State {
    fn connect(self: &Rc<Self>) {
        self.on_click(&self.fresh, Act::New);
        self.send.connect_clicked(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_| state.press()
        ));
        self.view.buffer().connect_changed(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_| state.sync()
        ));
        on_enter(
            &self.view,
            glib::clone!(
                #[weak(rename_to = state)]
                self,
                move || {
                    if state.reply.borrow().is_none() {
                        state.press();
                    }
                }
            ),
        );
        // Al llegar texto, el final se aleja antes de que se pueda seguir. Solo deja de seguirlo quien sube.
        let end = self.scroll.vadjustment();
        let last = Cell::new(0.0);
        end.connect_value_changed(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |end| {
                let value = end.value();
                if value + end.page_size() >= end.upper() - 24.0 {
                    state.following.set(true);
                } else if value < last.get() {
                    state.following.set(false);
                }
                last.set(value);
            }
        ));
        for what in ["upper", "page-size"] {
            end.connect_notify_local(
                Some(what),
                glib::clone!(
                    #[weak(rename_to = state)]
                    self,
                    move |end, _| {
                        if state.following.get() {
                            // Después: esto llega mientras se coloca la conversación, y lo de ahora no se vería.
                            let end = end.clone();
                            glib::idle_add_local_once(move || end.set_value(end.upper() - end.page_size()));
                        }
                    }
                ),
            );
        }
    }

    fn scope(&self) -> usize {
        self.scope.selected_item().map_or(0, |_| self.scope.selected() as usize)
    }

    fn written(&self) -> String {
        written(&self.view)
    }

    /// Enviar, o parar si está llegando una respuesta.
    fn press(&self) {
        if self.reply.borrow().is_some() {
            return self.act(Act::Stop);
        }
        let said = self.written();
        if !said.is_empty() {
            self.view.buffer().set_text("");
            self.act(Act::Send(said, self.scope()));
        }
    }

    fn act(&self, act: Act) {
        if act == Act::New {
            self.clear();
            self.view.grab_focus();
        }
        let run = self.run.borrow().clone();
        if let Some(run) = run {
            run(act);
        }
    }

    fn on_click(self: &Rc<Self>, button: &gtk::Button, act: Act) {
        button.connect_clicked(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move |_| state.act(act.clone())
        ));
    }

    fn add(&self, child: &impl IsA<gtk::Widget>) {
        self.talk.append(child);
        self.sync();
    }

    fn sync(&self) {
        let (running, started) = (self.reply.borrow().is_some(), self.talk.first_child().is_some());
        let written = !self.written().is_empty();
        let (icon, name) = if running { ("media-playback-stop-symbolic", text("Stop")) } else { ("go-up-symbolic", text("Send")) };
        self.send.set_icon_name(icon);
        self.send.set_tooltip_text(Some(name));
        self.send.update_property(&[gtk::accessible::Property::Label(name)]);
        self.send.set_sensitive(running || written);
        if written && !running {
            self.send.add_css_class("suggested-action");
        } else {
            self.send.remove_css_class("suggested-action");
        }
        let buffer = self.view.buffer();
        self.hint.set_visible(buffer.start_iter() == buffer.end_iter());
        self.fresh.set_sensitive(started);
        self.talk.set_visible(started);
        self.empty.set_visible(!started);
        self.ideas.set_visible(!started);
    }

    fn draw(&self) {
        self.drawing.set(false);
        if let Some((place, text)) = self.reply.borrow().as_ref().filter(|(_, text)| !text.trim().is_empty()) {
            place.set_halign(gtk::Align::Fill);
            markdown::show(place, text);
        }
    }

    fn finish(&self) {
        self.draw();
        if let Some((place, text)) = self.reply.take()
            && text.trim().is_empty()
        {
            self.talk.remove(&place);
        }
    }

    fn clear_problem(&self) {
        if let Some(card) = self.problem.take() {
            self.talk.remove(&card);
        }
    }

    fn clear(&self) {
        self.finish();
        self.problem.take();
        self.cards.borrow_mut().clear();
        while let Some(old) = self.talk.first_child() {
            self.talk.remove(&old);
        }
        self.sync();
    }
}

/// Un campo para escribir fuera de la conversación, con el mismo aspecto: el que la empieza.
pub struct Composer {
    pub root: gtk::Box,
    view: gtk::TextView,
    hint: gtk::Label,
}

impl Composer {
    /// `send` recibe lo escrito, y el campo se vacía.
    pub fn new(send: impl Fn(String) + 'static) -> Self {
        style::install();
        let Writer { root, view, hint, send: button } = Writer::new();
        button.set_icon_name("go-up-symbolic");
        button.set_tooltip_text(Some(text("Send")));
        button.update_property(&[gtk::accessible::Property::Label(text("Send"))]);
        button.set_sensitive(false);
        view.buffer().connect_changed(glib::clone!(
            #[weak]
            view,
            #[weak]
            hint,
            #[weak]
            button,
            move |buffer| {
                hint.set_visible(buffer.start_iter() == buffer.end_iter());
                let some = !written(&view).is_empty();
                button.set_sensitive(some);
                button.set_css_classes(if some { &["circular", "suggested-action"] } else { &["circular"] });
            }
        ));
        let press = Rc::new(glib::clone!(
            #[weak]
            view,
            move || {
                let said = written(&view);
                if !said.is_empty() {
                    view.buffer().set_text("");
                    send(said);
                }
            }
        ));
        let enter = press.clone();
        on_enter(&view, move || enter());
        button.connect_clicked(move |_| press());
        Self { root, view, hint }
    }

    /// Lo que se ve en el campo vacío.
    pub fn set_hint(&self, hint: &str) {
        show_hint(&self.view, &self.hint, hint);
    }

    pub fn written(&self) -> String {
        written(&self.view)
    }

    pub fn write(&self, said: &str) {
        self.view.buffer().set_text(said);
    }

    pub fn focus(&self) {
        self.view.grab_focus();
    }
}

struct Writer {
    root: gtk::Box,
    view: gtk::TextView,
    hint: gtk::Label,
    send: gtk::Button,
}

impl Writer {
    fn new() -> Self {
        let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).left_margin(10).right_margin(4).top_margin(9).bottom_margin(9).build();
        let writing = gtk::ScrolledWindow::builder()
            .child(&view)
            .hscrollbar_policy(gtk::PolicyType::Never)
            // Con la barra a la vista, una sola línea ocuparía el alto de la barra.
            .vscrollbar_policy(gtk::PolicyType::External)
            .propagate_natural_height(true)
            .max_content_height(140)
            .hexpand(true)
            .build();
        // Al crecer el campo, GTK conserva un rato el alto visible de antes y desplaza el texto como si no
        // cupiera: la primera línea queda cortada.
        writing.vadjustment().connect_value_changed(glib::clone!(
            #[weak]
            view,
            move |shown| {
                let height = f64::from(view.height());
                if height > shown.page_size() && height >= shown.upper() {
                    shown.configure(0.0, 0.0, shown.upper(), shown.step_increment(), shown.page_increment(), height);
                }
            }
        ));
        let hint = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .margin_start(10)
            .margin_top(9)
            .valign(gtk::Align::Start)
            .can_target(false)
            .css_classes(["dim-label"])
            .build();
        let over = gtk::Overlay::builder().child(&writing).build();
        over.add_overlay(&hint);
        let send = gtk::Button::builder().valign(gtk::Align::End).css_classes(["circular"]).build();
        let field = gtk::Box::builder().css_classes(["posy-field"]).build();
        field.append(&over);
        field.append(&send);
        field.set_hexpand(true);
        let root = gtk::Box::builder().css_classes(["posy-write"]).build();
        root.append(&field);
        Self { root, view, hint, send }
    }
}

fn show_hint(view: &gtk::TextView, label: &gtk::Label, hint: &str) {
    label.set_label(hint);
    view.update_property(&[gtk::accessible::Property::Label(hint)]);
}

fn written(view: &gtk::TextView) -> String {
    let buffer = view.buffer();
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).trim().into()
}

/// Intro envía; con Mayús, otra línea.
fn on_enter(view: &gtk::TextView, run: impl Fn() + 'static) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        view,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |keys, key, _, held| {
            let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && !held.contains(gdk::ModifierType::SHIFT_MASK);
            // Con un método de entrada, como el del japonés, Intro elige la palabra.
            if !enter || keys.current_event().is_some_and(|event| view.im_context_filter_keypress(&event)) {
                return glib::Propagation::Proceed;
            }
            run();
            glib::Propagation::Stop
        }
    ));
    view.add_controller(keys);
}

fn words(value: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(value).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).hexpand(true).css_classes(classes).build()
}
