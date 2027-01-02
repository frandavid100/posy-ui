//! Lo que necesita quien usa la app con un lector de pantalla o sin ratón.
use adw::prelude::*;
use gtk::{gdk, glib, glib::translate::*};
use std::{cell::RefCell, rc::Rc};

/// Hace que un lector de pantalla diga `text`. Es para lo que cambia en otra parte, como el número de
/// resultados de una búsqueda. Si lo que cambia es el nombre de lo enfocado, el lector ya lo dice, y
/// anunciarlo también lo repite. Sin lector de pantalla no hace nada.
pub fn announce(widget: &impl IsA<gtk::Accessible>, text: &str) {
    if !text.is_empty() && can_announce(widget) {
        widget.announce(text, gtk::AccessibleAnnouncementPriority::Medium);
    }
}

/// Sin el servicio de accesibilidad del escritorio, GTK pone un contexto de pruebas que no sabe
/// anunciar y cierra la app. Visto por Petal.
fn can_announce(widget: &impl IsA<gtk::Accessible>) -> bool {
    // `at_context()` no admite que no haya contexto, como pasa con `GTK_A11Y=none`.
    let context: Option<gtk::ATContext> = unsafe { from_glib_full(gtk::ffi::gtk_accessible_get_at_context(widget.as_ref().to_glib_none().0)) };
    context.is_some_and(|c| c.type_().name() != "GtkTestATContext")
}

/// Da nombre a las dos partes de un `AdwSplitButton`. Por su cuenta, libadwaita manda leer el botón
/// con el nombre de su flecha, y eso gana a cualquier nombre que se le ponga.
pub fn name_split(button: &adw::SplitButton, name: &str, list: &str) {
    if let Some(body) = button.first_child() {
        body.reset_relation(gtk::AccessibleRelation::LabelledBy);
        body.reset_relation(gtk::AccessibleRelation::DescribedBy);
        body.update_property(&[gtk::accessible::Property::Label(name)]);
    }
    if let Some(arrow) = button.last_child() {
        arrow.update_property(&[gtk::accessible::Property::Label(list)]);
    }
}

/// Hace que el lector encuentre las filas con un número (`AdwSpinRow`). Se llama una vez, al arrancar
/// la app y antes de crear ninguna. libadwaita las marca como decorativas, y Orca se pierde en ellas:
/// calla el título del diálogo, el del grupo y el número nuevo al subirlo o bajarlo con las flechas.
pub fn show_spin_rows() {
    let class = glib::Class::<adw::SpinRow>::from_type(adw::SpinRow::static_type()).expect("libadwaita está en marcha");
    // Es la clase y no cada fila, así que vale para todas. gtk-rs solo lo ofrece para clases propias.
    unsafe {
        gtk::ffi::gtk_widget_class_set_accessible_role(class.as_ref() as *const _ as *mut gtk::ffi::GtkWidgetClass, gtk::AccessibleRole::ListItem.into_glib());
    }
}

/// F6 y Mayús+F6 pasan de una zona de la ventana a otra: documento, panel lateral, barra… Hace falta
/// porque en el documento Tab ya sirve para otra cosa. `zones` da las zonas en orden, y se saltan las
/// que no se vean o no tengan nada que enfocar.
pub fn cycle_zones(window: &impl IsA<gtk::Window>, zones: impl Fn() -> Vec<gtk::Widget> + 'static) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = window.as_ref().downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        let others = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK | gdk::ModifierType::META_MASK;
        let Some(window) = weak.upgrade().filter(|_| key == gdk::Key::F6 && !state.intersects(others)) else { return glib::Propagation::Proceed };
        // En un menú o un diálogo abiertos, F6 no saca de ellos.
        if gtk::prelude::GtkWindowExt::focus(&window).is_some_and(|f| f.ancestor(gtk::Popover::static_type()).is_some() || f.ancestor(adw::Dialog::static_type()).is_some()) {
            return glib::Propagation::Proceed;
        }
        next_zone(&window, &zones(), state.contains(gdk::ModifierType::SHIFT_MASK));
        glib::Propagation::Stop
    });
    window.as_ref().add_controller(keys);
}

/// Pasa a la zona siguiente, o a la anterior. Para otra tecla o una orden de la app.
pub fn next_zone(window: &impl IsA<gtk::Window>, zones: &[gtk::Widget], back: bool) {
    let focus = gtk::prelude::GtkWindowExt::focus(window.as_ref());
    let here = zones.iter().position(|zone| focus.as_ref().is_some_and(|f| f == zone || f.is_ancestor(zone)));
    let count = zones.len();
    let first = here.unwrap_or(if back { 0 } else { count.wrapping_sub(1) });
    for step in 1..=count {
        let zone = &zones[(first + if back { count - step } else { step }) % count];
        if here != zones.iter().position(|z| z == zone) && zone.is_mapped() && zone.is_sensitive() && enter(zone) {
            // GTK solo enseña dónde está el foco al usar Tab o las flechas.
            window.as_ref().set_focus_visible(true);
            return;
        }
    }
}

fn enter(zone: &gtk::Widget) -> bool {
    (zone.is_focusable() && zone.grab_focus()) || zone.child_focus(gtk::DirectionType::TabForward)
}

/// Con Tab se entra en una lista y se sale de ella; por dentro se va con las flechas. De serie, GTK
/// para en cada fila, y con cien diapositivas el panel no se acaba nunca.
pub fn one_stop(list: &gtk::ListBox) {
    // Es de GTK 4.18, así que se busca por su nombre.
    if list.find_property("tab-behavior").is_some() {
        list.set_property("tab-behavior", gtk::ListTabBehavior::Item);
    }
}

/// Un botón que se llama por su función pero enseña un valor («Formato de número», con «Moneda»): el
/// lector de pantalla dice también el valor, y el de cada momento.
pub(crate) fn tell_value(button: &gtk::Widget, name: &str) {
    let Some(label) = label_in(button).filter(|l| l.label() != name) else { return };
    // En un `GtkMenuButton`, el foco lo tiene el botón de dentro.
    let target = if button.is::<gtk::MenuButton>() { button.first_child() } else { Some(button.clone()) };
    if let Some(target) = target {
        target.update_relation(&[gtk::accessible::Relation::DescribedBy(&[label.upcast_ref()])]);
    }
}

fn label_in(widget: &gtk::Widget) -> Option<gtk::Label> {
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        return Some(label.clone());
    }
    std::iter::successors(widget.first_child(), |w| w.next_sibling()).filter(|w| !w.is::<gtk::Popover>()).find_map(|w| label_in(&w))
}

/// El nombre de un lienzo que cuenta dónde se está (la celda de una hoja, por ejemplo): cada vez
/// que cambia, el lector de pantalla lo dice.
///
/// Orca calla un nombre que se parezca mucho al anterior («A10, 2.100 €» y «A11, 2.100 €»). Por eso
/// se vacía primero, que no se oye, y el nuevo se pone un instante después: seguidos, Orca solo
/// atendería al último y volvería a compararlo con el anterior.
#[derive(Default)]
pub struct SpokenName {
    last: RefCell<String>,
    pending: Rc<RefCell<Option<glib::SourceId>>>,
}

impl SpokenName {
    const PAUSE: std::time::Duration = std::time::Duration::from_millis(50);

    /// Pone el nombre, si no es el que ya tenía. Con una tecla mantenida solo se dice el último.
    pub fn set(&self, widget: &impl IsA<gtk::Widget>, name: &str) {
        if *self.last.borrow() == name {
            return;
        }
        let first = self.last.replace(name.into()).is_empty();
        if let Some(pending) = self.pending.take() {
            pending.remove();
        }
        let widget = widget.as_ref();
        if first {
            widget.update_property(&[gtk::accessible::Property::Label(name)]);
            return;
        }
        widget.update_property(&[gtk::accessible::Property::Label("")]);
        let (weak, name, pending) = (widget.downgrade(), name.to_owned(), self.pending.clone());
        let source = glib::timeout_add_local_once(Self::PAUSE, move || {
            pending.take();
            if let Some(widget) = weak.upgrade() {
                widget.update_property(&[gtk::accessible::Property::Label(&name)]);
            }
        });
        self.pending.replace(Some(source));
    }

    /// El último nombre puesto.
    pub fn get(&self) -> String {
        self.last.borrow().clone()
    }
}
