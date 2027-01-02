//! Un comentario abierto a todo el panel: lo dicho, en burbujas, y un campo para responder.
//!
//! La cabecera vale también para el asistente, que se abre igual.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::{gdk, gio, glib, prelude::*};

use crate::{assistant::Composer, i18n::text, icons, style};

/// Cómo se empieza: «Comentar» y «Preguntar», lado a lado al pie de la lista. Con uno solo, a todo el ancho.
pub struct Begin {
    pub root: gtk::Box,
    pub comment: gtk::Button,
    pub ask: gtk::Button,
}

impl Default for Begin {
    fn default() -> Self {
        Self::new()
    }
}

impl Begin {
    /// Sin ninguno hasta decir cuáles.
    pub fn new() -> Self {
        style::install();
        let root = gtk::Box::builder().spacing(6).homogeneous(true).css_classes(["posy-begin"]).visible(false).build();
        let [comment, ask] = [(icons::COMMENT, text("Comment")), (icons::ASSISTANT, text("Ask"))].map(|(icon, name)| {
            let line = gtk::Box::builder().spacing(6).halign(gtk::Align::Center).build();
            line.append(&gtk::Image::from_icon_name(icon));
            // Con el texto muy grande se corta antes que ensanchar el panel.
            line.append(&gtk::Label::builder().label(name).ellipsize(gtk::pango::EllipsizeMode::End).build());
            let button = gtk::Button::builder().child(&line).tooltip_text(name).visible(false).build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            root.append(&button);
            button
        });
        Self { root, comment, ask }
    }

    pub fn set_can_comment(&self, can: bool) {
        self.comment.set_visible(can);
        self.root.set_visible(can || self.ask.get_visible());
    }

    /// Solo con un servicio elegido.
    pub fn set_can_ask(&self, can: bool) {
        self.ask.set_visible(can);
        self.root.set_visible(can || self.comment.get_visible());
    }
}

/// La barra de una conversación: volver, de qué se habla y lo que se puede hacer con ella. Es la única
/// mientras está abierta: quien la enseña esconde la del panel.
pub struct Header {
    pub root: gtk::Box,
    tools: gtk::Box,
    pub back: gtk::Button,
    /// Lleva al sitio del documento.
    pub go: gtk::Button,
    pub more: gtk::MenuButton,
    title: gtk::Label,
    place: gtk::Label,
}

impl Default for Header {
    fn default() -> Self {
        Self::new()
    }
}

impl Header {
    pub fn new() -> Self {
        style::install();
        let flat = |icon: &str, name: &str| {
            let button = gtk::Button::builder().icon_name(icon).tooltip_text(name).valign(gtk::Align::Center).css_classes(["flat"]).build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            button
        };
        let back = flat("go-previous-symbolic", text("Back"));
        let line = |class: &str| gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).css_classes([class]).build();
        let (title, place) = (line("heading"), line("caption"));
        place.add_css_class("dim-label");
        let names = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
        names.append(&title);
        names.append(&place);
        let go = gtk::Button::builder().child(&names).valign(gtk::Align::Center).tooltip_text(text("Go to This Place")).css_classes(["flat", "posy-place"]).build();
        let more = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(text("More Options")).valign(gtk::Align::Center).css_classes(["flat"]).build();
        more.update_property(&[gtk::accessible::Property::Label(text("More Options"))]);
        let bar = adw::HeaderBar::builder().show_back_button(false).css_classes(["flat"]).build();
        bar.pack_start(&back);
        let tools = gtk::Box::builder().spacing(2).valign(gtk::Align::Center).build();
        tools.append(&more);
        let line = gtk::Box::builder().spacing(2).css_classes(["posy-line"]).build();
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["posy-head"]).build();
        root.append(&bar);
        root.append(&line);
        // Con los botones de la ventana a este lado, como en Mac, en la barra solo cabe volver: lo demás va
        // debajo, con lo dicho.
        let put = glib::clone!(
            #[weak]
            bar,
            #[weak]
            line,
            #[weak]
            tools,
            #[weak]
            go,
            move |layout: Option<&str>| {
                let below = layout.is_some_and(buttons_at_start);
                if go.parent().is_some() && below == line.get_visible() {
                    return;
                }
                if go.parent().is_some() {
                    if below {
                        bar.set_title_widget(None::<&gtk::Widget>);
                        bar.remove(&tools);
                    } else {
                        line.remove(&go);
                        line.remove(&tools);
                    }
                }
                line.set_visible(below);
                bar.set_show_title(!below);
                go.set_hexpand(below);
                if below {
                    line.append(&go);
                    line.append(&tools);
                } else {
                    bar.set_title_widget(Some(&go));
                    bar.pack_end(&tools);
                }
            }
        );
        if let Some(settings) = gtk::Settings::default() {
            put(settings.gtk_decoration_layout().as_deref());
            settings.connect_closure(
                "notify::gtk-decoration-layout",
                false,
                glib::closure_local!(
                    #[watch]
                    root,
                    move |settings: gtk::Settings, _: glib::ParamSpec| {
                        let _ = root;
                        put(settings.gtk_decoration_layout().as_deref());
                    }
                ),
            );
        }
        Self { root, tools, back, go, more, title, place }
    }

    /// De qué se habla, como «Trae guantes y botas», y dónde está. Lo vacío no ocupa sitio.
    pub fn set(&self, title: &str, place: &str) {
        self.title.set_label(title);
        self.place.set_label(place);
        self.place.set_visible(!place.is_empty());
        self.go.update_property(&[gtk::accessible::Property::Label(&[title, place].join(". "))]);
    }

    /// Si el texto lleva a su sitio. En una conversación por empezar no: es lo que está elegido.
    pub fn set_goes(&self, goes: bool) {
        self.go.set_can_target(goes);
        self.go.set_focusable(goes);
    }

    /// Otro botón, antes del menú.
    pub fn add(&self, button: &impl IsA<gtk::Widget>) {
        self.tools.insert_child_after(button, self.more.prev_sibling().as_ref());
    }
}

/// Si cerrar, minimizar o maximizar van al principio de la cabecera: antes de los dos puntos. En Mac
/// siempre, porque los pone el sistema y GTK no lo refleja en `gtk-decoration-layout`.
pub(crate) fn buttons_at_start(layout: &str) -> bool {
    cfg!(target_os = "macos") || layout.split(':').next().is_some_and(|start| start.split(',').any(|button| ["close", "minimize", "maximize"].contains(&button.trim())))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// Lo que la app necesita para encontrarlo. No se puede repetir ni cambiar: con él, el foco sigue
    /// en el mismo mensaje.
    pub id: String,
    pub author: String,
    /// La fecha en pocas letras, como la da [`crate::cards::ago`], y entera.
    pub when: String,
    pub date: String,
    pub text: String,
    /// De quien usa la app: a la derecha y en color.
    pub own: bool,
    /// Lo que ofrece su menú contextual: clave y texto.
    pub more: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub title: String,
    pub place: String,
    /// Sin ninguno está por empezar: lo escrito será el primero.
    pub messages: Vec<Message>,
    /// `None` si no se puede resolver.
    pub resolved: Option<bool>,
    /// Lo que ofrece el menú ⋮, sobre el comentario entero.
    pub more: Vec<(&'static str, String)>,
    /// Lo que se ve en el campo vacío, como «Responder». `None`, sin campo.
    pub hint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Volver a la lista. También con Escape.
    Back,
    Go,
    Resolve(bool),
    /// Lo escrito en el campo, que ya se ha vaciado.
    Send(String),
    /// Una clave de `Content::more`.
    Do(&'static str),
    /// El mensaje y una clave de `Message::more`.
    DoTo(String, &'static str),
}

pub struct Thread {
    pub root: gtk::Box,
    state: Rc<State>,
}

type Run = RefCell<Option<Rc<dyn Fn(Act)>>>;

glib::wrapper! {
    /// Un mensaje, al que se llega con el tabulador. Una caja de GTK no toma el foco aunque se le
    /// diga que puede: lo busca entre lo que lleva dentro, y aquí solo hay texto.
    pub struct Bubble(ObjectSubclass<imp::Bubble>) @extends gtk::Box, gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

mod imp {
    use gtk::{glib, prelude::*, subclass::prelude::*};

    #[derive(Default)]
    pub struct Bubble;

    #[glib::object_subclass]
    impl ObjectSubclass for Bubble {
        const NAME: &'static str = "PosyBubble";
        type Type = super::Bubble;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for Bubble {}
    impl WidgetImpl for Bubble {
        fn focus(&self, _: gtk::DirectionType) -> bool {
            !self.obj().has_focus() && self.grab_focus()
        }
        fn grab_focus(&self) -> bool {
            self.obj().root().inspect(|root| root.set_focus(Some(&*self.obj()))).is_some()
        }
    }
    impl BoxImpl for Bubble {}
}

struct State {
    root: gtk::Box,
    header: Header,
    resolve: gtk::ToggleButton,
    talk: gtk::Box,
    scroll: gtk::ScrolledWindow,
    field: Composer,
    content: RefCell<Content>,
    filling: Cell<bool>,
    run: Run,
}

impl Default for Thread {
    fn default() -> Self {
        Self::new()
    }
}

impl Thread {
    pub fn new() -> Self {
        let header = Header::new();
        let resolve = gtk::ToggleButton::builder().icon_name("object-select-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).build();
        header.add(&resolve);
        let talk = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).accessible_role(gtk::AccessibleRole::List).css_classes(["posy-chat"]).build();
        let scroll = gtk::ScrolledWindow::builder().child(&talk).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let state = Rc::new_cyclic(|weak: &std::rc::Weak<State>| {
            let weak = weak.clone();
            State {
                root: root.clone(),
                header,
                resolve,
                talk,
                scroll,
                field: Composer::new(move |said| {
                    if let Some(state) = weak.upgrade() {
                        state.act(Act::Send(said));
                    }
                }),
                content: RefCell::default(),
                filling: Cell::default(),
                run: RefCell::default(),
            }
        });
        root.append(&state.header.root);
        root.append(&state.scroll);
        root.append(&state.field.root);
        for (button, act) in [(&state.header.back, Act::Back), (&state.header.go, Act::Go)] {
            button.connect_clicked(glib::clone!(
                #[weak]
                state,
                move |_| state.act(act.clone())
            ));
        }
        state.resolve.connect_toggled(glib::clone!(
            #[weak]
            state,
            move |button| {
                if !state.filling.get() {
                    state.act(Act::Resolve(button.is_active()));
                }
            }
        ));
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            state,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                if key != gdk::Key::Escape {
                    return glib::Propagation::Proceed;
                }
                state.act(Act::Back);
                glib::Propagation::Stop
            }
        ));
        root.add_controller(keys);
        state.show();
        Self { root, state }
    }

    pub fn connect_act(&self, run: impl Fn(Act) + 'static) {
        self.state.run.replace(Some(Rc::new(run)));
    }

    /// Lo que se ve. Con lo mismo que antes no hace nada, y lo que se está escribiendo se queda.
    pub fn set(&self, content: Content) {
        let state = &self.state;
        if *state.content.borrow() == content {
            return;
        }
        let old = state.content.replace(content);
        state.show();
        if state.content.borrow().messages.len() > old.messages.len() && !old.messages.is_empty() {
            // Cuando lo nuevo tenga sitio: dos pasadas después.
            let waited = Cell::new(0);
            state.scroll.add_tick_callback(move |scroll, _| {
                if waited.replace(waited.get() + 1) < 2 {
                    return glib::ControlFlow::Continue;
                }
                let end = scroll.vadjustment();
                end.set_value(end.upper() - end.page_size());
                glib::ControlFlow::Break
            });
        }
    }

    pub fn written(&self) -> String {
        self.state.field.written()
    }

    /// Lo que hay en el campo, para empezar de nuevo o devolver lo que no se ha podido enviar.
    pub fn write(&self, said: &str) {
        self.state.field.write(said);
    }

    /// El foco, en el campo; sin él, en volver.
    pub fn focus(&self) {
        self.state.focus();
    }
}

impl State {
    fn focus(&self) {
        if self.field.root.get_visible() {
            self.field.focus();
        } else {
            self.header.back.grab_focus();
        }
    }

    fn act(&self, act: Act) {
        let run = self.run.borrow().clone();
        if let Some(run) = run {
            run(act);
        }
    }

    fn show(self: &Rc<Self>) {
        let content = self.content.borrow().clone();
        self.header.set(&content.title, &content.place);
        self.header.set_goes(!content.messages.is_empty());
        self.filling.set(true);
        self.resolve.set_visible(content.resolved.is_some());
        self.resolve.set_active(content.resolved == Some(true));
        let name = text(if content.resolved == Some(true) { "Reopen" } else { "Mark as Resolved" });
        self.resolve.set_tooltip_text(Some(name));
        self.resolve.update_property(&[gtk::accessible::Property::Label(text("Resolved"))]);
        self.filling.set(false);
        self.header.more.set_visible(!content.more.is_empty());
        let (menu, group) = self.menu(&content.more, Act::Do);
        self.header.more.set_menu_model(Some(&menu));
        self.header.more.insert_action_group("thread", Some(&group));
        self.field.root.set_visible(content.hint.is_some());
        self.field.set_hint(content.hint.as_deref().unwrap_or_default());

        let focused = self.talk.focus_child().map(|old| old.widget_name());
        while let Some(old) = self.talk.first_child() {
            self.talk.remove(&old);
        }
        for message in &content.messages {
            self.talk.append(&self.bubble(message));
        }
        if content.resolved == Some(true) {
            self.talk.append(&gtk::Label::builder().label(text("Resolved")).css_classes(["dim-label", "caption"]).build());
        }
        // Si no, el foco se iría del panel. Sigue en el mismo mensaje mientras exista: basta que cambie
        // una fecha para que se rehagan todos.
        if let Some(id) = focused {
            match std::iter::successors(self.talk.first_child(), |w| w.next_sibling()).find(|w| w.is::<Bubble>() && w.widget_name() == id) {
                Some(same) => {
                    // Aún no tiene sitio, y la lista se iría arriba del todo a buscarlo.
                    let view = self.scroll.child().and_downcast::<gtk::Viewport>();
                    view.iter().for_each(|view| view.set_scroll_to_focus(false));
                    same.grab_focus();
                    view.iter().for_each(|view| view.set_scroll_to_focus(true));
                }
                None => self.focus(),
            }
        }
    }

    fn bubble(self: &Rc<Self>, message: &Message) -> Bubble {
        let words = |value: &str, class: Option<&str>| {
            gtk::Label::builder().label(value).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(class.as_slice()).build()
        };
        let bubble: Bubble = glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .property("spacing", 3)
            .property("focusable", true)
            .property("accessible-role", gtk::AccessibleRole::ListItem)
            .build();
        bubble.set_widget_name(&message.id);
        if message.own {
            bubble.set_halign(gtk::Align::End);
            bubble.add_css_class("posy-said");
            bubble.set_tooltip_text(Some(&message.date).filter(|date| !date.is_empty()).map(|date| date.as_str()));
        } else {
            bubble.add_css_class("posy-answer");
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let author = words(&message.author, Some("heading"));
            author.set_hexpand(true);
            author.set_max_width_chars(1);
            head.append(&author);
            let when = gtk::Label::builder().label(&message.when).valign(gtk::Align::Baseline).css_classes(["caption", "dim-label"]).build();
            when.set_tooltip_text(Some(&message.date).filter(|date| !date.is_empty()).map(|date| date.as_str()));
            head.append(&when);
            bubble.append(&head);
        }
        bubble.append(&words(&message.text, None));
        let said = [message.author.as_str(), &message.when, &message.text].join(". ");
        bubble.update_property(&[gtk::accessible::Property::Label(&said)]);
        if !message.more.is_empty() {
            self.offer(&bubble, message);
        }
        bubble
    }

    fn menu(self: &Rc<Self>, entries: &[(&'static str, String)], act: impl Fn(&'static str) -> Act) -> (gio::Menu, gio::SimpleActionGroup) {
        let (menu, group) = (gio::Menu::new(), gio::SimpleActionGroup::new());
        for (key, name) in entries {
            menu.append(Some(name), Some(&format!("thread.{key}")));
            let action = gio::SimpleAction::new(key, None);
            let act = act(key);
            action.connect_activate(glib::clone!(
                #[weak(rename_to = state)]
                self,
                move |_, _| {
                    let act = act.clone();
                    // El menú que lo pide puede irse con lo que cambie.
                    glib::idle_add_local_once(move || state.act(act));
                }
            ));
            group.add_action(&action);
        }
        (menu, group)
    }

    /// El menú contextual de una burbuja: con el ratón, al mantener el dedo y con el teclado.
    fn offer(self: &Rc<Self>, bubble: &Bubble, message: &Message) {
        let id = message.id.clone();
        let (menu, group) = self.menu(&message.more, |key| Act::DoTo(id.clone(), key));
        bubble.insert_action_group("thread", Some(&group));
        let root = self.root.downgrade();
        let open = glib::clone!(
            #[weak]
            bubble,
            move |at: Option<(f64, f64)>| {
                let Some(root) = root.upgrade() else { return };
                let (x, y) = at.unwrap_or((f64::from(bubble.width()) / 2.0, f64::from(bubble.height())));
                let Some(at) = bubble.compute_point(&root, &gtk::graphene::Point::new(x as f32, y as f32)) else { return };
                let popover = gtk::PopoverMenu::from_model(Some(&menu));
                popover.insert_action_group("thread", Some(&group));
                popover.set_has_arrow(false);
                popover.set_halign(gtk::Align::Start);
                popover.set_parent(&root);
                popover.set_pointing_to(Some(&gdk::Rectangle::new(at.x() as i32, at.y() as i32, 1, 1)));
                // Con el ratón, el foco puede estar en lo que se escribe, y allí se queda.
                let before = root.root().and_then(|window| window.focus()).unwrap_or_else(|| bubble.upcast());
                popover.connect_closed(move |popover| {
                    let popover = popover.clone();
                    let before = before.downgrade();
                    glib::idle_add_local_once(move || {
                        popover.unparent();
                        if let Some(before) = before.upgrade().filter(|before| before.is_mapped()) {
                            before.grab_focus();
                        }
                    });
                });
                popover.popup();
            }
        );
        let open = Rc::new(open);
        let click = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
        let run = open.clone();
        click.connect_pressed(move |click, _, x, y| {
            click.set_state(gtk::EventSequenceState::Claimed);
            run(Some((x, y)));
        });
        bubble.add_controller(click);
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        let run = open.clone();
        press.connect_pressed(move |press, x, y| {
            press.set_state(gtk::EventSequenceState::Claimed);
            run(Some((x, y)));
        });
        bubble.add_controller(press);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, held| {
            if key == gdk::Key::Menu || key == gdk::Key::F10 && held.contains(gdk::ModifierType::SHIFT_MASK) {
                open(None);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        bubble.add_controller(keys);
    }
}
