//! El menú de un elemento (tabla, imagen, forma…): uno solo para cambiarlo y para insertarlo.
//!
//! - Arriba, el título. En un submenú, el del submenú y una flecha para volver.
//! - En medio, los ajustes, repartidos en submenús por tema de un solo nivel.
//! - Abajo, siempre a la vista, las opciones de insertar.
//!
//! Lo que no se puede usar se ve en gris. Un submenú se pone en gris solo, cuando no queda nada
//! utilizable dentro: la app solo tiene que activar y desactivar sus acciones.
//!
//! Crear los menús al abrir la ventana cuesta más que el resto de la barra: `LazyMenu` y
//! `fill_when_opened` los dejan para la primera vez que se abren.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::{gdk, gio, glib, prelude::*};

use crate::{i18n::text, style};

const HOME: &str = "home";
/// Ancho mínimo; el menú crece si un texto lo necesita.
const WIDTH: i32 = 280;
/// Lo que ocupan fuera del menú la barra inferior, la flecha y un margen.
const AROUND: i32 = 80;
const MIN_HEIGHT: i32 = 80;

pub struct ElementMenu {
    /// Se puede poner en cualquier botón, también prestado al de «Más opciones».
    pub popover: gtk::Popover,
    title: String,
    stack: gtk::Stack,
    home: Page,
    insert: Page,
    /// Lo que hace la app cada vez que se abre.
    opening: Opening,
    /// Lo que se mira después: qué va en gris y cuánto sitio hay.
    settle: Run,
}

type Run = Rc<dyn Fn()>;
type Opening = Rc<RefCell<Vec<Run>>>;

impl ElementMenu {
    pub fn new(title: &str) -> Self {
        Self::inside(empty(title), title)
    }

    fn inside(popover: gtk::Popover, title: &str) -> Self {
        let back = gtk::Button::builder().icon_name("go-previous-symbolic").css_classes(["flat"]).tooltip_text(text("Back")).visible(false).valign(gtk::Align::Center).build();
        back.update_property(&[gtk::accessible::Property::Label(text("Back"))]);
        let label = gtk::Label::builder().label(title).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build();
        let header = gtk::Box::builder().css_classes(["posy-header"]).build();
        header.append(&back);
        header.append(&label);

        let stack = gtk::Stack::builder().vhomogeneous(false).hhomogeneous(true).interpolate_size(true).transition_type(gtk::StackTransitionType::SlideLeftRight).build();
        let home = Page::new(&popover);
        stack.add_titled(&home.body, Some(HOME), title);
        let scroll = gtk::ScrolledWindow::builder().child(&stack).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).propagate_natural_width(true).build();

        let insert = Page::new(&popover);
        let footer = gtk::Box::builder().orientation(gtk::Orientation::Vertical).visible(false).build();
        footer.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        footer.append(&insert.body);

        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).width_request(WIDTH).build();
        content.append(&header);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        content.append(&scroll);
        content.append(&footer);
        popover.set_child(Some(&content));

        stack.connect_visible_child_notify(glib::clone!(
            #[weak]
            back,
            #[weak]
            label,
            move |stack| {
                if let Some(page) = stack.visible_child() {
                    label.set_label(&stack.page(&page).title().unwrap_or_default());
                }
                back.set_visible(!at_home(stack));
            }
        ));
        back.connect_clicked(glib::clone!(
            #[weak]
            stack,
            move |_| go_home(&stack)
        ));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            stack,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                if key == gdk::Key::Escape && !at_home(&stack) {
                    go_home(&stack);
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }
        ));
        popover.add_controller(keys);
        let settle: Run = Rc::new(glib::clone!(
            #[weak]
            popover,
            #[weak]
            scroll,
            #[weak]
            header,
            #[weak]
            footer,
            #[weak]
            stack,
            move || {
                footer.set_visible(footer.last_child().is_some_and(|body| body.first_child().is_some()));
                refresh(&stack);
                // GTK no abre un menú más alto que el sitio que tiene: se desplaza la parte central.
                let window = popover.root().map_or(800, |root| root.height());
                let fixed = [header.upcast_ref::<gtk::Widget>(), footer.upcast_ref()].map(|w| w.measure(gtk::Orientation::Vertical, -1).1);
                scroll.set_max_content_height((window - AROUND - fixed[0] - fixed[1]).max(MIN_HEIGHT));
            }
        ));
        // Después de los avisos de la app, que puede llenar un submenú al abrirse el menú.
        let opening = Opening::default();
        let (run, ready) = (opening.clone(), settle.clone());
        popover.connect_local("show", true, move |_| {
            open(&run);
            ready();
            None
        });
        popover.connect_closed(glib::clone!(
            #[weak]
            stack,
            move |_| stack.set_visible_child_full(HOME, gtk::StackTransitionType::None)
        ));
        Self { popover, title: title.into(), stack, home, insert, opening, settle }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// El botón de la barra que abre este menú hacia arriba.
    pub fn button(&self, icon: &str) -> gtk::MenuButton {
        button(icon, &self.title, &self.popover)
    }

    /// Llama a `run` cada vez que se abre, para poner al día lo que enseña o llenar un submenú. Sirve
    /// igual en un `LazyMenu`, también la primera vez; el `connect_show` del menú, puesto al llenarlo, no.
    pub fn connect_opening(&self, run: impl Fn() + 'static) {
        self.opening.borrow_mut().push(Rc::new(run));
    }

    /// Vuelve a mirar qué submenús van en gris. Al abrir el menú y al cambiar una acción ya se hace
    /// solo; hace falta si la app cambia el contenido de un submenú con el menú abierto.
    pub fn refresh(&self) {
        refresh(&self.stack);
    }

    /// Los ajustes que no necesitan submenú.
    pub fn home(&self) -> &Page {
        &self.home
    }

    /// Las opciones de insertar: abajo, separadas y visibles también dentro de los submenús.
    pub fn insert(&self) -> &Page {
        &self.insert
    }

    /// Añade un submenú detrás de lo que ya hay en la página principal.
    pub fn submenu(&self, title: &str) -> Page {
        let page = Page::new(&self.popover);
        let name = format!("submenu-{}", self.stack.pages().n_items());
        self.stack.add_titled(&page.body, Some(&name), title);
        let entry = row(title, Some("go-next-symbolic"));
        // La entrada y su página comparten nombre: así se encuentran la una a la otra.
        entry.set_widget_name(&name);
        self.home.body.append(&entry);
        entry.connect_clicked(glib::clone!(
            #[weak(rename_to = stack)]
            self.stack,
            move |entry| {
                stack.set_visible_child_name(&entry.widget_name());
                // Si el foco estaba en la entrada, GTK ya lo ha llevado a la página.
                if let Some(page) = stack.visible_child().filter(|page| page.focus_child().is_none()) {
                    page.child_focus(gtk::DirectionType::TabForward);
                }
            }
        ));
        page
    }
}

/// Un `ElementMenu` que se crea la primera vez que se abre. Se pone en la barra con `Tool::lazy_menu`.
pub struct LazyMenu {
    /// Vacío hasta que se abre. Sirve para saber cuándo se cierra.
    pub popover: gtk::Popover,
    title: String,
}

impl LazyMenu {
    /// `fill` pone en el menú lo mismo que se pondría en uno normal.
    pub fn new(title: &str, fill: impl FnOnce(&ElementMenu) + 'static) -> Self {
        let (popover, name) = (empty(title), title.to_owned());
        let first: Rc<RefCell<Option<Run>>> = Rc::default();
        let made = first.clone();
        fill_when_opened(&popover, move |popover| {
            let menu = ElementMenu::inside(popover.clone(), &name);
            fill(&menu);
            // El aviso de que se abre ya ha empezado: los que lo esperan desde ahora no lo oyen esta vez.
            open(&menu.opening);
            (menu.settle)();
            made.replace(Some(menu.settle));
        });
        // Los que ya lo esperaban pueden llenar algo después.
        popover.connect_local("show", true, move |_| {
            if let Some(settle) = first.take() {
                settle();
            }
            None
        });
        Self { popover, title: title.into() }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn button(&self, icon: &str) -> gtk::MenuButton {
        button(icon, &self.title, &self.popover)
    }
}

/// Llama a `fill` la primera vez que se abre `popover`, antes de medirlo.
pub fn fill_when_opened<P: IsA<gtk::Popover> + IsA<gtk::Widget>>(popover: &P, fill: impl FnOnce(&P) + 'static) {
    let fill = Cell::new(Some(fill));
    popover.connect_realize(move |popover| {
        if let Some(fill) = fill.take() {
            fill(popover);
        }
    });
}

/// El menú de `model` en `button`, como `set_menu_model`, pero sin crear sus filas hasta que se abre. Si
/// lleva controles propios (`add_child`), usa `fill_when_opened`: antes de tener el modelo no hay dónde ponerlos.
pub fn set_lazy_menu_model(button: &gtk::MenuButton, model: &impl IsA<gio::MenuModel>) {
    let (popover, model) = (gtk::PopoverMenu::from_model(gio::MenuModel::NONE), model.clone());
    fill_when_opened(&popover, move |popover| popover.set_menu_model(Some(&model)));
    popover.update_relation(&[gtk::accessible::Relation::LabelledBy(&[button.upcast_ref()])]);
    button.set_popover(Some(&popover));
}

fn open(opening: &Opening) {
    // Copia: uno puede añadir otro.
    let opening = opening.borrow().clone();
    opening.iter().for_each(|run| run());
}

fn empty(title: &str) -> gtk::Popover {
    style::install();
    let popover = gtk::Popover::builder().position(gtk::PositionType::Top).css_classes(["posy-menu"]).build();
    popover.update_property(&[gtk::accessible::Property::Label(title)]);
    popover
}

fn button(icon: &str, title: &str, popover: &gtk::Popover) -> gtk::MenuButton {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&gtk::Image::from_icon_name("pan-up-symbolic"));
    let button = gtk::MenuButton::builder().child(&content).direction(gtk::ArrowType::Up).tooltip_text(title).popover(popover).css_classes(["flat"]).build();
    button.update_property(&[gtk::accessible::Property::Label(title)]);
    button
}

/// Una página del menú. Se llena en el orden en que se quiere ver.
#[derive(Clone)]
pub struct Page {
    body: gtk::Box,
    popover: glib::WeakRef<gtk::Popover>,
}

impl Page {
    fn new(popover: &gtk::Popover) -> Self {
        Self { body: gtk::Box::new(gtk::Orientation::Vertical, 2), popover: popover.downgrade() }
    }

    /// Una orden: hace la acción y cierra el menú. En gris cuando la acción no está disponible.
    pub fn command(&self, label: &str, action: &str) -> gtk::Button {
        self.command_with(label, action, None)
    }

    pub fn command_with(&self, label: &str, action: &str, target: Option<&glib::Variant>) -> gtk::Button {
        let button = self.callback(label, || {});
        button.set_action_target_value(target);
        button.set_action_name(Some(action));
        button
    }

    /// Una orden sin acción. La app decide cuándo se puede usar con `set_sensitive`.
    pub fn callback(&self, label: &str, run: impl Fn() + 'static) -> gtk::Button {
        let button = row(label, None);
        let popover = self.popover.clone();
        button.connect_clicked(move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            run();
        });
        self.widget(&button);
        button
    }

    /// Un ajuste que está puesto o quitado, con una acción de estado booleano. No cierra el menú.
    pub fn switch(&self, label: &str, action: &str) -> gtk::Switch {
        let switch = gtk::Switch::builder().valign(gtk::Align::Center).action_name(action).build();
        let name = gtk::Label::builder().label(label).xalign(0.0).hexpand(true).mnemonic_widget(&switch).build();
        let line = gtk::Box::builder().spacing(12).css_classes(["posy-row"]).build();
        line.append(&name);
        line.append(&switch);
        switch.bind_property("sensitive", &name, "sensitive").sync_create().build();
        // También se puede pulsar en el nombre.
        let click = gtk::GestureClick::new();
        click.connect_released(glib::clone!(
            #[weak]
            switch,
            move |_, _, _, _| {
                switch.activate();
            }
        ));
        name.add_controller(click);
        self.widget(&line);
        switch.connect_sensitive_notify(refresh_around);
        switch
    }

    /// Un título para lo que viene debajo, como «Insertar forma» sobre su cuadrícula.
    pub fn heading(&self, text: &str) {
        self.body.append(&gtk::Label::builder().label(text).xalign(0.0).css_classes(["heading", "posy-heading"]).build());
    }

    pub fn separator(&self) {
        self.body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    }

    /// Cualquier otro control: una paleta, unas muestras, una cuadrícula.
    pub fn widget(&self, widget: &impl IsA<gtk::Widget>) {
        self.body.append(widget);
        widget.connect_sensitive_notify(refresh_around);
    }
}

fn row(label: &str, icon: Option<&str>) -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.append(&gtk::Label::builder().label(label).xalign(0.0).hexpand(true).build());
    if let Some(icon) = icon {
        line.append(&gtk::Image::from_icon_name(icon));
    }
    gtk::Button::builder().child(&line).css_classes(["flat", "posy-row"]).build()
}

fn at_home(stack: &gtk::Stack) -> bool {
    stack.visible_child_name().is_none_or(|name| name == HOME)
}

/// Vuelve a la lista y deja el foco en el submenú del que se sale.
fn go_home(stack: &gtk::Stack) {
    let from = stack.visible_child_name();
    stack.set_visible_child_name(HOME);
    if let Some(entry) = stack.child_by_name(HOME).and_then(|home| children(&home).find(|w| Some(w.widget_name()) == from)) {
        entry.grab_focus();
    }
}

/// Pone en gris los submenús en los que no se puede usar nada.
fn refresh(stack: &gtk::Stack) {
    let Some(home) = stack.child_by_name(HOME) else { return };
    for entry in children(&home) {
        if let Some(page) = stack.child_by_name(&entry.widget_name()) {
            entry.set_sensitive(usable(&page));
        }
    }
}

pub(crate) fn refresh_around(widget: &impl IsA<gtk::Widget>) {
    if let Some(stack) = widget.ancestor(gtk::Stack::static_type()).and_downcast::<gtk::Stack>() {
        refresh(&stack);
    }
}

fn usable(widget: &gtk::Widget) -> bool {
    widget.get_sensitive() && (widget.is_focusable() || children(widget).any(|child| usable(&child)))
}

fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
    std::iter::successors(widget.first_child(), |child| child.next_sibling())
}
