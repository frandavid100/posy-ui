//! Revisión: comentarios, errores y correcciones en tarjetas, con un filtro por tipo. Los comentarios se
//! abren a todo el panel.
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gtk::{gio, glib, prelude::*};

use crate::{
    cards,
    i18n::{fill, text},
    icons,
    rows::{self, List, Rows},
    style,
    thread::{self, Content, Message, Thread},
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
    /// De quien usa la app: se ve a la derecha y en color.
    pub own: bool,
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
    /// Lo ha escrito quien usa la app, como en [`Reply::own`].
    pub own: bool,
    /// Una conversación con el asistente: al pulsarla llega [`Act::Open`] y la app pone su página con
    /// [`Review::show_page`].
    pub page: bool,
    /// Se abre a todo el panel aunque no se pueda responder, como las notas de una hoja. Con respuestas
    /// o con `can_reply` se abre siempre.
    pub opens: bool,
    /// Botones a la vista: clave y texto. Si van a cambiar algo, la app recibe la clave.
    pub actions: Vec<(&'static str, String)>,
    /// Lo mismo, dentro del menú ⋮. En un comentario abierto, `resolve` y `reopen` son el botón ✓.
    pub more: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Ir hasta ese sitio del documento. También al abrir un comentario.
    Go(String),
    /// Una de las claves de `actions` o `more`.
    Do(String, &'static str),
    /// Una de las claves de `set_all`.
    All(&'static str),
    Reply(String, String),
    /// «Comentar»: la app llama a [`Review::compose`] con lo que está elegido.
    Comment,
    /// Lo escrito en un comentario nuevo. La app lo añade, llama a `set` y lo abre con `sidebar.reveal`.
    /// Si no se ha podido, a `compose` otra vez con lo escrito.
    New(String),
    /// «Preguntar»: la app abre una conversación vacía con [`Review::show_page`].
    Ask,
    /// Una tarjeta con `page`.
    Open(String),
    /// Elegir una versión anterior para comparar.
    Compare,
    EndComparison,
}

pub struct Review {
    pub root: gtk::Box,
    /// La lista o, en su lugar, el comentario abierto.
    pub(crate) pages: gtk::Stack,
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
}

type Run = RefCell<Option<Rc<dyn Fn(Act)>>>;

struct State {
    filter: gtk::DropDown,
    pages: gtk::Stack,
    footer: gtk::Box,
    can_compare: Cell<bool>,
    comment: gtk::Button,
    ask: gtk::Button,
    /// De qué será el comentario nuevo: el texto elegido y su sitio.
    about: RefCell<(String, String)>,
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
    /// El comentario abierto.
    opened: RefCell<Option<String>>,
    /// La conversación abierta con el asistente, que es de la app.
    paged: RefCell<Option<String>>,
    thread: OnceCell<Thread>,
    /// Las respuestas a medio escribir, por comentario, mientras no están en el campo.
    drafts: RefCell<HashMap<String, String>>,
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
        let compare = gtk::Button::builder().hexpand(true).visible(false).build();
        let footer = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-add"]).visible(false).build();
        let begin = gtk::Box::builder().spacing(6).homogeneous(true).visible(false).build();
        let [comment, ask] = [(icons::COMMENT, text("Comment")), (icons::ASSISTANT, text("Ask"))].map(|(icon, name)| {
            let line = gtk::Box::builder().spacing(6).halign(gtk::Align::Center).build();
            line.append(&gtk::Image::from_icon_name(icon));
            line.append(&style::button_label(name));
            let button = gtk::Button::builder().child(&line).visible(false).build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            begin.append(&button);
            button
        });
        footer.append(&begin);
        footer.append(&compare);
        root.append(&choices);
        root.append(&compared);
        root.append(&note);
        // Uno encima de otro: en 240 px no caben los dos nombres.
        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-all"]).visible(false).build();
        root.append(&all);
        root.append(&cards);
        root.append(&empty);
        let scroll = gtk::ScrolledWindow::builder().child(&root).hscrollbar_policy(gtk::PolicyType::Never).build();
        let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(180).vexpand(true).build();
        pages.add_named(&scroll, Some("list"));
        let state = Rc::new(State {
            pages: pages.clone(),
            footer: footer.clone(),
            can_compare: Cell::default(),
            comment,
            ask,
            about: RefCell::default(),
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
            opened: RefCell::default(),
            paged: RefCell::default(),
            thread: OnceCell::new(),
            drafts: RefCell::default(),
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
        state.connect(&state.comment, Act::Comment);
        state.connect(&state.ask, Act::Ask);
        state.rebuild();
        let review = Self { root, pages, footer, state };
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
            self.state.refresh();
        }
    }

    /// Enseña solo un tipo, o todos con `None`. Si hay un comentario abierto, vuelve a la lista.
    pub fn set_filter(&self, kind: Option<usize>) {
        self.state.close(false);
        self.state.filter.set_selected(kind.map_or(0, |k| k as u32 + 1));
    }

    /// Pasa el filtro a ese tipo, salvo que esté en «Todo», donde ya se ve.
    pub fn show_kind(&self, kind: usize) {
        self.state.close(false);
        if !matches!(self.state.filter.selected(), 0 | gtk::INVALID_LIST_POSITION) {
            self.set_filter(Some(kind));
        }
    }

    /// Lleva la vista y el foco a una tarjeta, o abre el comentario. Devuelve si está en la lista.
    pub(crate) fn reveal(&self, id: &str) -> bool {
        let Some((kind, opens, page)) = self.state.findings.borrow().iter().find(|f| f.id == id).map(|f| (f.kind, opens(f), f.page)) else { return false };
        // Solo se cambia el filtro si la esconde.
        if !matches!(self.state.filter.selected(), 0 | gtk::INVALID_LIST_POSITION) && self.state.filter.selected() != kind as u32 + 1 {
            self.set_filter(Some(kind));
        }
        if page {
            self.state.act(Act::Open(id.into()));
        } else if opens {
            self.state.wanted.replace(None);
            self.state.open(id);
        } else {
            self.state.close(false);
            self.state.seek(id);
        }
        true
    }

    /// El nombre de la versión con la que se compara, o `None` si no se compara. Las diferencias
    /// son hallazgos como los demás.
    pub fn set_comparison(&self, with: Option<&str>) {
        if with.is_some() {
            self.state.close(false);
        }
        self.state.comparing.set(with.is_some());
        let label = text(if with.is_some() { "End Comparison" } else { "Compare with an Earlier Version…" });
        self.state.compare.set_child(Some(&style::button_label(label)));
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
            let button = gtk::Button::builder().child(&style::button_label(name)).build();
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
        self.state.can_compare.set(can);
        self.state.compare.set_visible(can);
        self.state.sync_footer();
    }

    /// Enseña «Comentar» al pie de la lista.
    pub fn set_can_comment(&self, can: bool) {
        self.state.comment.set_visible(can);
        self.state.sync_footer();
    }

    /// Enseña «Preguntar» junto a «Comentar»: solo con un servicio elegido.
    pub fn set_can_ask(&self, can: bool) {
        self.state.ask.set_visible(can);
        self.state.sync_footer();
    }

    /// Empieza un comentario: a todo el panel, vacío y con el campo abajo. `title` es el texto elegido o
    /// la celda, y `place`, dónde está. En el campo sale `said` o, si está vacío, lo que se dejó a medias.
    pub fn compose(&self, title: &str, place: &str, said: &str) {
        let state = &self.state;
        state.about.replace((title.into(), place.into()));
        if !said.is_empty() {
            state.close(false);
            state.drafts.borrow_mut().insert(NEW.into(), said.into());
        }
        state.open(NEW);
    }

    /// Pone a todo el panel una conversación con el asistente, con su propia [`thread::Header`] arriba.
    /// `id` es el de su tarjeta, o vacío si aún no tiene. La app le da el foco.
    pub fn show_page(&self, id: &str, page: &impl IsA<gtk::Widget>) {
        let state = &self.state;
        state.keep_draft();
        state.opened.replace(None);
        state.paged.replace(Some(id.into()));
        let page = page.upcast_ref::<gtk::Widget>();
        if let Some(old) = state.pages.child_by_name("page").filter(|old| old != page) {
            state.pages.remove(&old);
        }
        if page.parent().is_none() {
            state.pages.add_named(page, Some("page"));
        }
        state.pages.set_visible_child_name("page");
        state.sync_footer();
    }

    /// Vuelve de una conversación a la lista, con el foco en su tarjeta. `id` es el que tenga ya.
    pub fn close_page(&self, id: &str) {
        if self.state.paged.borrow().is_some() {
            self.state.paged.replace(Some(id.into()));
            self.state.close(true);
        }
    }

    pub fn connect_act(&self, run: impl Fn(Act) + 'static) {
        self.state.run.replace(Some(Rc::new(run)));
    }
}

impl State {
    fn sync_footer(&self) {
        let begin = self.comment.get_visible() || self.ask.get_visible();
        if let Some(row) = self.comment.parent() {
            row.set_visible(begin);
        }
        let any = self.can_compare.get() || begin;
        self.footer.set_visible(any && self.opened.borrow().is_none() && self.paged.borrow().is_none());
    }

    fn act(&self, act: Act) {
        let run = self.run.borrow().clone();
        if let Some(run) = run {
            run(act);
        }
    }

    fn rebuild(self: &Rc<Self>) {
        let findings = self.findings.borrow();
        self.drafts.borrow_mut().retain(|id, _| id == NEW || findings.iter().any(|f| f.id == *id));
        let kind = match self.filter.selected() {
            0 | gtk::INVALID_LIST_POSITION => None,
            n => Some(n as usize - 1),
        };
        let kinds = self.kinds.borrow();
        let shown = findings.iter().filter(|f| kind.is_none_or(|k| f.kind == k)).map(|f| Shown { finding: f.clone(), kind: kinds.get(f.kind).map(|k| (k.icon, k.name.clone())) });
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

    /// Lleva el foco a una tarjeta de la lista y la pone arriba.
    fn seek(self: &Rc<Self>, id: &str) {
        let waiting = self.wanted.replace(Some(id.into())).is_some();
        if waiting {
            return;
        }
        let Some(root) = self.cards.parent() else { return };
        let weak = Rc::downgrade(self);
        let placed = Cell::new(false);
        // La lista se puede rehacer mientras tanto, y hasta el segundo paso los sitios son los de antes.
        root.add_tick_callback(move |root, _| {
            let Some(state) = weak.upgrade() else { return glib::ControlFlow::Break };
            let Some(id) = state.wanted.borrow().clone() else { return glib::ControlFlow::Break };
            if !root.is_mapped() || !placed.replace(true) {
                return glib::ControlFlow::Continue;
            }
            let Some(index) = state.rows.position(|shown| shown.finding.id == id) else {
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
    }

    fn thread(self: &Rc<Self>) -> &Thread {
        self.thread.get_or_init(|| {
            let thread = Thread::new();
            thread.connect_act(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |act| state.answer(act)
            ));
            self.pages.add_named(&thread.root, Some("thread"));
            thread
        })
    }

    fn answer(self: &Rc<Self>, act: thread::Act) {
        let Some(id) = self.opened.borrow().clone() else { return };
        match act {
            thread::Act::Back => self.close(true),
            thread::Act::Send(said) if id == NEW => {
                self.act(Act::New(said));
                // Si la app no lo ha abierto ni ha vuelto a pedirlo.
                if self.opened.borrow().as_deref() == Some(NEW) && self.thread().written().is_empty() {
                    self.close(true);
                }
            }
            _ if id == NEW => {}
            thread::Act::Go => self.act(Act::Go(id)),
            thread::Act::Resolve(on) => self.act(Act::Do(id, if on { RESOLVE } else { REOPEN })),
            thread::Act::Send(said) => self.act(Act::Reply(id, said)),
            thread::Act::Do(key) | thread::Act::DoTo(_, key) => self.act(Act::Do(id, key)),
        }
    }

    /// Abre un comentario a todo el panel y pone el foco en él.
    fn open(self: &Rc<Self>, id: &str) {
        let thread = self.thread();
        if self.opened.borrow().as_deref() != Some(id) {
            self.keep_draft();
            self.paged.replace(None);
            self.opened.replace(Some(id.into()));
            thread.write(&self.drafts.borrow_mut().remove(id).unwrap_or_default());
        }
        self.refresh();
        self.pages.set_visible_child_name("thread");
        self.sync_footer();
        // Ir al sitio puede haberse llevado el foco al documento.
        glib::idle_add_local_once(glib::clone!(
            #[weak(rename_to = state)]
            self,
            move || {
                if state.opened.borrow().is_some() {
                    state.thread().focus();
                }
            }
        ));
    }

    /// Vuelve a la lista. Con `back`, el foco va a la tarjeta de la que se viene.
    fn close(self: &Rc<Self>, back: bool) {
        self.keep_draft();
        let paged = self.paged.take();
        let asking = paged.is_some();
        let Some(id) = self.opened.take().or(paged) else { return };
        let inside = self.pages.focus_child().is_some();
        self.pages.set_visible_child_name("list");
        self.sync_footer();
        if back && id.is_empty() {
            if asking { &self.ask } else { &self.comment }.grab_focus();
            return;
        }
        let card = self.rows.position(|shown| shown.finding.id == id).and_then(|index| self.rows.row(index));
        match card {
            Some(card) if back => drop(card.child_focus(gtk::DirectionType::TabForward)),
            None if back => self.seek(&id),
            _ if inside => drop(self.filter.grab_focus()),
            _ => {}
        }
    }

    fn keep_draft(&self) {
        let (Some(id), Some(thread)) = (self.opened.borrow().clone(), self.thread.get()) else { return };
        let said = thread.written();
        if !said.trim().is_empty() {
            self.drafts.borrow_mut().insert(id, said);
        }
    }

    /// Pone al día el comentario abierto, o vuelve a la lista si ya no está.
    fn refresh(self: &Rc<Self>) {
        let Some(id) = self.opened.borrow().clone() else { return };
        let content = if id == NEW {
            let (title, place) = self.about.borrow().clone();
            Some(Content { title, place, hint: Some(text("Write a Comment").into()), ..Default::default() })
        } else {
            self.findings.borrow().iter().find(|f| f.id == id).map(content)
        };
        match content {
            Some(content) => self.thread().set(content),
            None => {
                self.thread().write("");
                self.close(false);
            }
        }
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
        let opens = opens(finding);
        // Todo el texto es un botón: pulsarlo lleva al sitio y, si es un comentario, lo abre.
        let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
        body.append(&head);
        for (value, class) in [(&finding.text, None), (&finding.detail, Some("dim-label"))] {
            if !value.is_empty() {
                let words = words(value, class.as_slice());
                if opens {
                    words.set_lines(4);
                    words.set_ellipsize(gtk::pango::EllipsizeMode::End);
                }
                body.append(&words);
            }
        }
        let count = match finding.replies.len() {
            0 => String::new(),
            1 => text("1 reply").into(),
            n => fill(text("{n} replies"), &[("n", &n.to_string())]),
        };
        if !count.is_empty() {
            body.append(&words(&count, &["dim-label"]));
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
        let go = gtk::Button::builder().child(&body).css_classes(["flat", "posy-go"]).build();
        if !opens {
            go.set_tooltip_text(Some(text("Go to This Place")));
        }
        let resolved = if finding.resolved { text("Resolved") } else { "" };
        let said: Vec<&str> = [finding.title.as_str(), &finding.text, &finding.detail, &finding.problem, &count, resolved].into_iter().filter(|part| !part.is_empty()).collect();
        go.update_property(&[gtk::accessible::Property::Label(&said.join(". "))]);
        self.connect(&go, if finding.page { Act::Open(finding.id.clone()) } else { Act::Go(finding.id.clone()) });
        if opens && !finding.page {
            let id = finding.id.clone();
            go.connect_clicked(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |_| state.open(&id)
            ));
        }
        // Con botones propios, ⋮ va arriba: abajo solo hay opciones.
        let deciding = !finding.actions.is_empty();
        if deciding && !opens && !finding.more.is_empty() {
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
        // Lo de un comentario está dentro, al abrirlo.
        if !deciding && !opens && !finding.more.is_empty() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            line.append(&gtk::Box::builder().hexpand(true).build());
            line.append(&self.more(finding));
            card.append(&line);
        }
        if deciding {
            card.add_css_class("deciding");
            let names: Vec<&str> = finding.actions.iter().map(|(_, name)| name.as_str()).collect();
            for (button, (key, _)) in cards::options(&card, &names).iter().zip(&finding.actions) {
                self.connect(button, Act::Do(finding.id.clone(), key));
            }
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

/// El comentario por empezar, que aún no tiene tarjeta.
const NEW: &str = "";
const RESOLVE: &str = "resolve";
const REOPEN: &str = "reopen";

fn opens(finding: &Finding) -> bool {
    finding.page || finding.opens || finding.can_reply || !finding.replies.is_empty()
}

/// Lo que se ve de un comentario abierto.
fn content(finding: &Finding) -> Content {
    let message =
        |id, author: &String, date: &String, text: &String, own| Message { id, author: author.clone(), when: date.clone(), text: text.clone(), own, ..Default::default() };
    let first = message(finding.id.clone(), &finding.title, &finding.date, &finding.text, finding.own);
    // Una respuesta se reconoce por quién la dice y qué dice, y no por su puesto: se puede quitar otra
    // de antes. Si hay varias iguales, por su orden entre ellas. La fecha cambia sola, así que no cuenta.
    let replies = finding.replies.iter().enumerate().map(|(i, reply)| {
        let same = finding.replies[..i].iter().filter(|old| (&old.author, &old.text) == (&reply.author, &reply.text)).count();
        message([&reply.author, &reply.text, &same.to_string()].map(String::as_str).join("\n"), &reply.author, &reply.date, &reply.text, reply.own)
    });
    let resolves = |(key, _): &(&str, String)| [RESOLVE, REOPEN].contains(key);
    Content {
        title: finding.detail.clone(),
        place: String::new(),
        messages: std::iter::once(first).chain(replies).collect(),
        resolved: finding.more.iter().any(resolves).then_some(finding.resolved),
        more: finding.more.iter().filter(|entry| !resolves(entry)).cloned().collect(),
        hint: finding.can_reply.then(|| text("Reply").into()),
    }
}

/// Un texto que ocupa el ancho del panel y nunca lo ensancha.
fn words(value: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(value).xalign(0.0).hexpand(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).css_classes(classes).build()
}
