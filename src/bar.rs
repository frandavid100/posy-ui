//! La barra inferior: qué herramientas se ven siempre, cuáles si hay sitio y cuáles esperan en ⋮.
//!
//! La app da sus herramientas por grupos y dice qué hay seleccionado; la barra las coloca. Al
//! seleccionar una tabla o una imagen, sus herramientas pasan delante.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gtk::{gdk, glib, prelude::*};

use crate::{ElementMenu, LazyMenu, access, i18n::text, style};

/// Dónde está una herramienta. Lo elige la app, o quien la usa con `Toolbar::set_placement`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    /// Siempre en la barra. Si no cabe, la barra se desplaza.
    Always,
    /// En la barra mientras haya sitio; si no, en «Más opciones».
    IfRoom,
    /// Solo en «Más opciones».
    More,
}

pub struct Tool {
    pub(crate) id: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) label: String,
    widget: gtk::Widget,
    pub(crate) placement: Cell<Placement>,
    subject: Option<&'static str>,
    pub(crate) only: bool,
    first_out: bool,
}

impl Tool {
    /// Cualquier control. En «Más opciones», un botón se ve como una fila, uno con menú lo abre, y
    /// cualquier otro (un tamaño, una lista) aparece entero junto a su nombre.
    pub fn new(id: &'static str, icon: &'static str, label: &str, widget: &impl IsA<gtk::Widget>) -> Self {
        let widget = widget.clone().upcast::<gtk::Widget>();
        if widget.tooltip_text().is_none() {
            widget.set_tooltip_text(Some(label));
        }
        widget.update_property(&[gtk::accessible::Property::Label(label)]);
        if widget.is::<gtk::Button>() || widget.is::<gtk::MenuButton>() {
            access::tell_value(&widget, label);
        }
        Self { id, icon, label: label.into(), widget, placement: Cell::new(Placement::IfRoom), subject: None, only: false, first_out: false }
    }

    /// Un botón que ejecuta una acción.
    pub fn button(id: &'static str, icon: &'static str, label: &str, action: &str) -> Self {
        let button = gtk::Button::builder().icon_name(icon).css_classes(["flat"]).build();
        button.set_action_name(Some(action));
        Self::new(id, icon, label, &button)
    }

    /// Un botón que se queda puesto, con una acción de estado booleano.
    pub fn toggle(id: &'static str, icon: &'static str, label: &str, action: &str) -> Self {
        let button = gtk::ToggleButton::builder().icon_name(icon).css_classes(["flat"]).build();
        button.set_action_name(Some(action));
        Self::new(id, icon, label, &button)
    }

    /// El menú de un elemento, con su título como nombre.
    pub fn menu(id: &'static str, icon: &'static str, menu: &ElementMenu) -> Self {
        Self::new(id, icon, menu.title(), &menu.button(icon))
    }

    /// Igual, con un menú que se crea al abrirlo.
    pub fn lazy_menu(id: &'static str, icon: &'static str, menu: &LazyMenu) -> Self {
        Self::new(id, icon, menu.title(), &menu.button(icon))
    }

    pub fn placed(self, placement: Placement) -> Self {
        self.placement.set(placement);
        self
    }

    /// La primera que pasa a «Más opciones» cuando falta sitio, vaya donde vaya en la barra. No cambia
    /// el orden, ni nada si quien usa la app la ha puesto siempre en la barra.
    pub fn hidden_first(mut self) -> Self {
        self.first_out = true;
        self
    }

    /// Pasa delante cuando está seleccionado este elemento.
    pub fn of(mut self, subject: &'static str) -> Self {
        self.subject = Some(subject);
        self
    }

    /// Solo existe mientras está seleccionado su elemento.
    pub fn only_of(mut self, subject: &'static str) -> Self {
        self.only = true;
        self.of(subject)
    }
}

/// Herramientas que van juntas, separadas del resto por una línea. El título se ve en ⋮.
pub struct Group {
    pub(crate) title: String,
    pub(crate) tools: Vec<Tool>,
    /// El orden en la barra, que puede cambiar quien usa la app.
    pub(crate) order: RefCell<Vec<usize>>,
    content: gtk::Box,
    separator: gtk::Separator,
}

impl Group {
    pub fn new(title: &str, tools: Vec<Tool>) -> Self {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        tools.iter().for_each(|tool| content.append(&tool.widget));
        let order = RefCell::new((0..tools.len()).collect());
        Self { title: title.into(), tools, order, content, separator: gtk::Separator::new(gtk::Orientation::Vertical) }
    }

    pub(crate) fn ordered(&self) -> Vec<&Tool> {
        self.order.borrow().iter().map(|index| &self.tools[*index]).collect()
    }
}

const GAP: i32 = 3;
/// Los márgenes de la barra, a los dos lados.
const PADDING: i32 = 12;
/// Ancho mínimo de «Más opciones».
const WIDTH: i32 = 240;
/// Lo que ocupan fuera de ⋮ la barra, la flecha y un margen.
const AROUND: i32 = 80;

pub(crate) type Save = Rc<dyn Fn(&str)>;

/// La app la guarda mientras exista su ventana.
pub struct Toolbar {
    pub root: gtk::Widget,
    pub(crate) groups: Vec<Group>,
    /// Lo que va a la derecha, como el resumen de la selección de Stem.
    end: Option<Tool>,
    end_wanted: Cell<bool>,
    more: gtk::MenuButton,
    menu: gtk::Popover,
    list: gtk::Box,
    /// Los controles que están ahora dentro de ⋮, y su grupo.
    inside: RefCell<Vec<(gtk::Widget, gtk::Box)>>,
    width: Cell<i32>,
    subject: Cell<Option<&'static str>>,
    /// Se está pasando de ⋮ al menú de una herramienta.
    lending: Cell<bool>,
    closed: RefCell<Vec<Rc<dyn Fn()>>>,
    /// Guarda lo que se elija en «Personalizar la barra». Sin él, no se ofrece.
    pub(crate) save: RefCell<Option<Save>>,
}

impl Toolbar {
    pub fn new(groups: Vec<Group>, end: Option<Tool>) -> Rc<Self> {
        style::install();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        for group in &groups {
            line.append(&group.separator);
            line.append(&group.content);
        }
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&line)
            .hexpand(true)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .hscrollbar_policy(gtk::PolicyType::External)
            .css_classes(["undershoot-start", "undershoot-end"])
            .build();
        // La rueda corriente también desplaza la barra.
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        wheel.connect_scroll(glib::clone!(
            #[weak]
            scrolled,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, _, dy| {
                let position = scrolled.hadjustment();
                position.set_value(position.value() + dy * 40.0);
                glib::Propagation::Stop
            }
        ));
        scrolled.add_controller(wheel);

        let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).width_request(WIDTH).build();
        let rows = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).propagate_natural_width(true).build();
        let menu = gtk::Popover::builder().child(&rows).css_classes(["posy-menu"]).build();
        let more = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .direction(gtk::ArrowType::Up)
            .popover(&menu)
            .tooltip_text(text("More Options"))
            .css_classes(["flat"])
            .build();
        more.update_property(&[gtk::accessible::Property::Label(text("More Options"))]);

        let row = gtk::Box::builder().spacing(GAP).css_classes(["posy-bar"]).build();
        row.append(&scrolled);
        if let Some(end) = &end {
            row.append(&end.widget);
        }
        row.append(&more);
        // Una capa vacía dice el ancho que hay, sea cual sea el de las herramientas.
        let ruler = gtk::DrawingArea::builder().can_target(false).build();
        let root = gtk::Overlay::builder().child(&row).build();
        root.add_overlay(&ruler);

        let bar = Rc::new(Self {
            root: root.upcast(),
            groups,
            end,
            end_wanted: Cell::new(true),
            more,
            menu,
            list,
            inside: RefCell::default(),
            width: Cell::new(0),
            subject: Cell::new(None),
            lending: Cell::new(false),
            closed: RefCell::default(),
            save: RefCell::default(),
        });
        let weak = Rc::downgrade(&bar);
        ruler.connect_resize(move |_, width, _| {
            // Durante el reparto del espacio no se puede cambiar lo que se ve.
            let weak = weak.clone();
            glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(bar) = weak.upgrade().filter(|bar| bar.width.replace(width) != width) {
                    bar.layout();
                }
                glib::ControlFlow::Break
            });
        });
        let weak = Rc::downgrade(&bar);
        // Se llena antes de abrirse, para que el teclado encuentre la primera fila.
        bar.more.set_create_popup_func(move |more| {
            if let Some(bar) = weak.upgrade().filter(|bar| more.popover().as_ref() == Some(&bar.menu)) {
                bar.fill();
            }
        });
        // El foco empieza en una fila: en un control, las flechas le cambiarían el valor.
        bar.menu.connect_show(glib::clone!(
            #[weak(rename_to = list)]
            bar.list,
            move |_| {
                if let Some(row) = siblings(list.first_child()).find(|row| row.is::<gtk::Button>() && row.is_sensitive()) {
                    row.grab_focus();
                }
            }
        ));
        let weak = Rc::downgrade(&bar);
        bar.menu.connect_closed(move |_| {
            let Some(bar) = weak.upgrade() else { return };
            bar.take_back();
            if !bar.lending.get() {
                let closed = bar.closed.borrow().clone();
                closed.iter().for_each(|run| run());
            }
        });
        bar
    }

    /// Sigue a la selección: el nombre del elemento, o ninguno.
    pub fn follow(&self, subject: Option<&'static str>) {
        if self.subject.replace(subject) != subject {
            self.layout();
        }
    }

    /// Cambia el sitio de una herramienta, para guardar lo que elija quien usa la app.
    pub fn set_placement(&self, id: &str, placement: Placement) {
        if let Some(tool) = self.tools().find(|tool| tool.id == id) {
            tool.placement.set(placement);
            self.layout();
        }
    }

    /// Enseña o quita lo de la derecha. Su sitio se guarda siempre, para que las herramientas no
    /// bailen: conviene darle un ancho fijo con `width_request`.
    pub fn show_end(&self, wanted: bool) {
        if self.end_wanted.replace(wanted) != wanted {
            self.layout();
        }
    }

    /// Avisa cuando se cierra «Más opciones», por ejemplo para devolver el foco al documento. No
    /// avisa si se cierra para abrir el menú de una herramienta: ese tiene su propio aviso.
    pub fn connect_more_closed(&self, run: impl Fn() + 'static) {
        self.closed.borrow_mut().push(Rc::new(run));
    }

    /// Abre una herramienta por su nombre, esté en la barra o en ⋮, como al pulsarla: un menú se
    /// despliega, un botón se pulsa y un control recibe el foco. `false` si ahora no se puede usar,
    /// porque está en gris o es de un elemento que no está seleccionado.
    pub fn open(self: &Rc<Self>, id: &str) -> bool {
        let Some(tool) = self.tools().chain(&self.end).find(|tool| tool.id == id) else { return false };
        let waits = !tool.widget.get_visible();
        if !self.root.is_mapped() || !tool.widget.is_sensitive() || self.placement(tool).is_none() || (waits && !self.more.is_mapped()) {
            return false;
        }
        let owner = tool.widget.downcast_ref::<gtk::MenuButton>();
        let lent = self.more.popover().filter(|menu| *menu != self.menu);
        if let Some(lent) = &lent {
            if owner.is_some_and(|owner| owner.popover().is_none()) && lent.is_visible() {
                return true; // Ya está abierta en ⋮.
            }
            // Ese menú vuelve a su botón en cuanto pueda; después se abre este.
            lent.popdown();
            let (weak, id) = (Rc::downgrade(self), id.to_owned());
            glib::idle_add_local_once(move || {
                if let Some(bar) = weak.upgrade() {
                    bar.open(&id);
                }
            });
            return true;
        }
        for other in self.tools().chain(&self.end).filter(|other| other.id != id) {
            if let Some(menu) = other.widget.downcast_ref::<gtk::MenuButton>().and_then(|other| other.popover()) {
                menu.popdown();
            }
        }
        if let (true, None, false) = (waits, owner, tool.widget.is::<gtk::Button>()) {
            // El control se usa dentro de ⋮.
            self.more.popup();
            tool.widget.child_focus(gtk::DirectionType::TabForward);
            return true;
        }
        self.lending.set(waits && owner.is_some());
        self.menu.popdown();
        self.lending.set(false);
        if !waits && let Some(line) = tool.widget.ancestor(gtk::Viewport::static_type()).and_downcast::<gtk::Viewport>() {
            line.scroll_to(&tool.widget, None);
        }
        match (owner, tool.widget.downcast_ref::<gtk::Button>()) {
            (Some(owner), _) if waits => self.lend(owner),
            (Some(owner), _) => owner.popup(),
            (_, Some(button)) => button.emit_clicked(),
            _ => {
                tool.widget.child_focus(gtk::DirectionType::TabForward);
            }
        }
        true
    }

    pub(crate) fn tools(&self) -> impl Iterator<Item = &Tool> {
        self.groups.iter().flat_map(|group| group.ordered())
    }

    fn own(&self, tool: &Tool) -> bool {
        tool.subject.is_some() && tool.subject == self.subject.get()
    }

    /// El sitio que le toca ahora. Nada si es de un elemento que no está seleccionado.
    fn placement(&self, tool: &Tool) -> Option<Placement> {
        match tool.placement.get() {
            _ if tool.only && !self.own(tool) => None,
            Placement::More if self.own(tool) => Some(Placement::IfRoom),
            placement => Some(placement),
        }
    }

    pub(crate) fn layout(&self) {
        if self.width.get() == 0 {
            return;
        }
        self.menu.popdown();
        self.take_back();
        let cost = |widget: &gtk::Widget| {
            widget.set_visible(true);
            widget.measure(gtk::Orientation::Horizontal, -1).1 + GAP
        };
        let mut available = self.width.get() - PADDING - cost(self.more.upcast_ref());
        for (i, group) in self.groups.iter().enumerate() {
            group.content.set_visible(true);
            available -= if i > 0 { cost(group.separator.upcast_ref()) + GAP } else { 0 };
        }
        let mut turns: Vec<(&Tool, i32)> = Vec::new();
        for tool in self.tools() {
            let width = cost(&tool.widget);
            match self.placement(tool) {
                Some(Placement::Always) => available -= width,
                Some(Placement::IfRoom) => turns.push((tool, width)),
                _ => {}
            }
        }
        if let Some(end) = &self.end {
            let width = cost(&end.widget);
            let room = available >= width;
            available -= if room { width } else { 0 };
            end.widget.set_visible(room && self.end_wanted.get());
        }
        turns.sort_by_key(|(tool, _)| (!self.own(tool), tool.first_out));
        let mut shown = Vec::new();
        for (tool, width) in turns {
            // La primera que no cabe hace esperar a las siguientes: la barra se llena siempre en orden.
            if width > available {
                break;
            }
            available -= width;
            shown.push(tool.id);
        }
        let mut before = false;
        for group in &self.groups {
            let mut order = group.ordered();
            order.sort_by_key(|tool| !self.own(tool));
            let mut previous: Option<&gtk::Widget> = None;
            let mut any = false;
            for tool in order {
                group.content.reorder_child_after(&tool.widget, previous);
                previous = Some(&tool.widget);
                let visible = self.placement(tool) == Some(Placement::Always) || shown.contains(&tool.id);
                tool.widget.set_visible(visible);
                any |= visible;
            }
            group.content.set_visible(any);
            group.separator.set_visible(any && before);
            before |= any;
        }
        self.more.set_visible(self.save.borrow().is_some() || self.end_waits() || self.tools().any(|tool| self.waits(tool)));
    }

    fn waits(&self, tool: &Tool) -> bool {
        self.placement(tool).is_some() && !tool.widget.get_visible()
    }

    fn end_waits(&self) -> bool {
        self.end_wanted.get() && self.end.as_ref().is_some_and(|end| !end.widget.get_visible())
    }

    /// Lo que no está en la barra, con una sección por grupo.
    fn fill(self: &Rc<Self>) {
        self.take_back();
        if let Some(rows) = self.list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() {
            rows.set_max_content_height((self.root.root().map_or(800, |root| root.height()) - AROUND).max(120));
        }
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        for group in &self.groups {
            let waiting: Vec<_> = group.ordered().into_iter().filter(|tool| self.waits(tool)).collect();
            if waiting.is_empty() {
                continue;
            }
            self.section();
            self.list.append(&gtk::Label::builder().label(&group.title).xalign(0.0).css_classes(["dim-label", "caption-heading", "posy-caption"]).build());
            for tool in waiting {
                self.list.append(&self.row(tool));
            }
        }
        if let Some(end) = self.end.as_ref().filter(|_| self.end_waits()) {
            self.section();
            self.list.append(&self.row(end));
        }
        if self.save.borrow().is_some() {
            self.section();
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.append(&gtk::Image::from_icon_name("emblem-system-symbolic"));
            line.append(&gtk::Label::builder().label(text("Customize Toolbar…")).xalign(0.0).hexpand(true).build());
            let row = gtk::Button::builder().child(&line).css_classes(["flat", "posy-row"]).build();
            let weak = Rc::downgrade(self);
            row.connect_clicked(move |_| {
                if let Some(bar) = weak.upgrade() {
                    bar.menu.popdown();
                    bar.customize(&bar.root);
                }
            });
            self.list.append(&row);
        }
    }

    fn section(&self) {
        if self.list.first_child().is_some() {
            self.list.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        }
    }

    fn row(self: &Rc<Self>, tool: &Tool) -> gtk::Widget {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        if !tool.icon.is_empty() {
            line.append(&gtk::Image::from_icon_name(tool.icon));
        }
        let owner = tool.widget.downcast_ref::<gtk::MenuButton>();
        // Un botón que ya dice algo, como un resumen, lo dice también aquí.
        let label = owner.and_then(|owner| owner.child()).and_downcast::<gtk::Label>().map_or_else(|| tool.label.clone().into(), |label| label.label());
        line.append(&gtk::Label::builder().label(label).xalign(0.0).hexpand(true).build());
        if owner.is_some() {
            line.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        } else if !tool.widget.is::<gtk::Button>() {
            let home = tool.widget.parent().and_downcast::<gtk::Box>().expect("las herramientas están en cajas");
            home.remove(&tool.widget);
            tool.widget.set_visible(true);
            line.append(&tool.widget);
            line.add_css_class("posy-row");
            // El icono y el nombre van en gris con el control.
            for part in siblings(line.first_child()).filter(|part| *part != tool.widget) {
                tool.widget.bind_property("sensitive", &part, "sensitive").sync_create().build();
            }
            line.add_controller(leave_with_arrows());
            self.inside.borrow_mut().push((tool.widget.clone(), home));
            return line.upcast();
        } else if tool.widget.downcast_ref::<gtk::ToggleButton>().is_some_and(|button| button.is_active()) {
            line.append(&gtk::Image::from_icon_name("object-select-symbolic"));
        }
        let row = gtk::Button::builder().child(&line).css_classes(["flat", "posy-row"]).sensitive(tool.widget.get_sensitive()).build();
        let (weak, widget) = (Rc::downgrade(self), tool.widget.clone());
        row.connect_clicked(move |_| {
            let Some(bar) = weak.upgrade() else { return };
            bar.lending.set(widget.is::<gtk::MenuButton>());
            bar.menu.popdown();
            bar.lending.set(false);
            if let Some(owner) = widget.downcast_ref::<gtk::MenuButton>() {
                bar.lend(owner);
            } else if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                button.emit_clicked();
            }
        });
        row.upcast()
    }

    /// Devuelve a la barra los controles que se estaban viendo dentro de ⋮.
    fn take_back(&self) {
        for (widget, home) in self.inside.take() {
            if let Some(line) = widget.parent().and_downcast::<gtk::Box>() {
                line.remove(&widget);
            }
            widget.set_visible(false);
            home.append(&widget);
        }
    }

    /// Abre en ⋮ el menú de una herramienta que no está a la vista, y se lo devuelve al cerrarse.
    fn lend(&self, owner: &gtk::MenuButton) {
        let Some(menu) = owner.popover() else { return };
        owner.set_popover(gtk::Popover::NONE);
        self.more.set_popover(Some(&menu));
        let handler = Rc::new(Cell::new(None));
        let (more, own, owner, taken) = (self.more.clone(), self.menu.clone(), owner.clone(), handler.clone());
        handler.set(Some(menu.connect_closed(move |menu| {
            if let Some(id) = taken.take() {
                menu.disconnect(id);
            }
            let (more, own, owner, menu) = (more.clone(), own.clone(), owner.clone(), menu.clone());
            // La opción elegida se ejecuta después de cerrarse.
            glib::idle_add_local_once(move || {
                more.set_popover(Some(&own));
                owner.set_popover(Some(&menu));
                // Al cambiar de botón, un menú pierde su superficie. Si el puntero no se ha movido,
                // GTK todavía lo busca en el que se acaba de cerrar, y sin ella la app se cierra.
                for menu in [&own, &menu] {
                    if menu.root().is_some() {
                        WidgetExt::realize(menu);
                    }
                }
            });
        })));
        self.more.popup();
    }
}

/// Dentro de ⋮, las flechas pasan de fila también desde un control, como un número.
fn leave_with_arrows() -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(|keys, key, _, _| {
        let Some(row) = keys.widget() else { return glib::Propagation::Proceed };
        let moved = match key {
            gdk::Key::Down | gdk::Key::KP_Down => siblings(row.next_sibling()).any(|row| row.child_focus(gtk::DirectionType::TabForward)),
            gdk::Key::Up | gdk::Key::KP_Up => std::iter::successors(row.prev_sibling(), |row| row.prev_sibling()).any(|row| row.child_focus(gtk::DirectionType::TabForward)),
            _ => return glib::Propagation::Proceed,
        };
        if !moved {
            row.error_bell();
        }
        glib::Propagation::Stop
    });
    keys
}

fn siblings(first: Option<gtk::Widget>) -> impl Iterator<Item = gtk::Widget> {
    std::iter::successors(first, |widget| widget.next_sibling())
}
