//! Elegir un color: con el selector estándar de GTK, como en Leaf, o entre los diez colores del
//! tema del documento, que van debajo en su propia sección.
//!
//! Un color del tema se da por su sitio, no por su valor, para que el documento lo guarde ligado
//! al tema y cambie con él. El selector de GTK no sabe hacerlo: solo devuelve el valor.
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use gtk::{gdk, glib, prelude::*};

use crate::{i18n::text, menu::refresh_around, style};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Color {
    /// La opción sin color: «Automático», «Sin relleno»…
    None,
    /// El sitio en `Palette::set_theme`.
    Theme(usize),
    Fixed(gdk::RGBA),
}

/// Fondo 1, texto 1, fondo 2, texto 2 y los seis énfasis: el orden de Excel y PowerPoint.
pub type Theme = [gdk::RGBA; 10];

/// El tamaño de cada muestra. GTK las hace de 48 × 32, y el menú no cabría en una ventana estrecha.
const SWATCH: (i32, i32) = (28, 24);

/// Se rellena la primera vez que se va a ver: el selector de GTK tarda, y una app puede tener muchas
/// paletas que nadie abre.
#[derive(Clone)]
pub struct Palette {
    pub root: gtk::Box,
    state: Rc<State>,
}

struct State {
    none: Option<String>,
    pick: Rc<dyn Fn(Color)>,
    theme: Rc<RefCell<Theme>>,
    current: Rc<Current>,
    parts: OnceCell<Parts>,
}

struct Parts {
    chooser: gtk::Widget,
    /// Las muestras del tema, con su botón.
    areas: Vec<(gtk::Button, gtk::DrawingArea)>,
    /// La señal de la opción sin color.
    clear: Option<(gtk::Button, gtk::Image)>,
}

/// El color de lo que está seleccionado en el documento.
#[derive(Default)]
struct Current {
    color: Cell<Option<Color>>,
    /// Se ha pulsado algo desde que se marcó el color. GTK también avisa cuando lo marca la app.
    armed: Cell<bool>,
}

impl Palette {
    /// `none` es el nombre de la opción sin color, o `None` si no la hay. Al elegir, el menú que la contiene se cierra.
    pub fn new<'a>(none: impl Into<Option<&'a str>>, pick: impl Fn(Color) + 'static) -> Self {
        style::install();
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-palette"]).build();
        let state = Rc::new(State {
            none: none.into().map(str::to_owned),
            pick: Rc::new(pick),
            theme: Rc::new(RefCell::new([gdk::RGBA::WHITE; 10])),
            current: Rc::default(),
            parts: OnceCell::new(),
        });
        // Un menú se realiza justo antes de medirse por primera vez. Si se esperase a ver la paleta,
        // el menú cambiaría de ancho al entrar en su submenú.
        let ready = state.clone();
        root.connect_root_notify(move |root| {
            if ready.parts.get().is_some() || root.root().is_none() {
                return;
            }
            let Some(menu) = root.ancestor(gtk::Popover::static_type()) else { return };
            if menu.is_realized() {
                return ready.build(root);
            }
            let (ready, root) = (ready.clone(), root.downgrade());
            menu.connect_realize(move |_| {
                if let Some(root) = root.upgrade() {
                    ready.build(&root);
                }
            });
        });
        // Fuera de un menú, o si ha llegado a él de otra forma.
        let ready = state.clone();
        root.connect_map(move |root| ready.build(root));
        Self { root, state }
    }

    /// Los colores del documento abierto. Se puede llamar cada vez: si no cambian, no hace nada.
    pub fn set_theme(&self, theme: &Theme) {
        if self.state.theme.replace(*theme) != *theme
            && let Some(parts) = self.state.parts.get()
        {
            parts.areas.iter().for_each(|(_, area)| area.queue_draw());
        }
    }

    /// El color de la selección, para marcarlo. Con `None`, o si no se llama, no se marca ninguno.
    /// Uno fijo se marca solo en el selector estándar, aunque coincida con uno del tema.
    pub fn set_current(&self, color: Option<Color>) {
        self.state.current.color.set(color);
        self.state.show_current();
    }
}

impl State {
    fn build(&self, root: &gtk::Box) {
        if self.parts.get().is_some() {
            return;
        }
        let choose = |button: &gtk::Button, color: Color| {
            let pick = self.pick.clone();
            button.connect_clicked(move |button| {
                close(button);
                pick(color);
            });
        };
        let mut areas = Vec::new();
        let row = gtk::Box::builder().homogeneous(true).css_classes(["posy-theme"]).build();
        for index in 0..self.theme.borrow().len() {
            let (colors, state) = (self.theme.clone(), self.current.clone());
            let (button, area) = swatch(&name(index), move || (colors.borrow()[index], state.color.get() == Some(Color::Theme(index))));
            choose(&button, Color::Theme(index));
            row.append(&button);
            areas.push((button, area));
        }
        let caption = gtk::Label::builder().label(text("Theme Colors")).xalign(0.0).css_classes(["posy-title"]).build();
        let chooser = standard(self.pick.clone(), self.current.clone()).upcast::<gtk::Widget>();
        root.append(&chooser);
        root.append(&caption);
        root.append(&row);
        let clear = self.none.as_deref().map(|none| {
            let check = gtk::Image::builder().icon_name("object-select-symbolic").visible(false).build();
            // El nombre no se mueve al aparecer la señal.
            let line = gtk::CenterBox::new();
            line.set_center_widget(Some(&gtk::Label::new(Some(none))));
            line.set_end_widget(Some(&check));
            let clear = gtk::Button::builder().child(&line).accessible_role(gtk::AccessibleRole::Radio).css_classes(["flat", "posy-row"]).build();
            clear.update_property(&[gtk::accessible::Property::Label(none)]);
            choose(&clear, Color::None);
            root.append(&clear);
            (clear, check)
        });
        let _ = self.parts.set(Parts { chooser, areas, clear });
        self.show_current();
        // Vacía parecía no tener nada que usar, y su submenú podía estar en gris.
        refresh_around(root);
    }

    fn show_current(&self) {
        let Some(parts) = self.parts.get() else { return };
        let color = self.current.color.get();
        mark(&parts.chooser, &self.current);
        let check = |button: &gtk::Button, on| {
            let state = if on { gtk::AccessibleTristate::True } else { gtk::AccessibleTristate::False };
            button.update_state(&[gtk::accessible::State::Checked(state)]);
        };
        for (index, (button, area)) in parts.areas.iter().enumerate() {
            check(button, color == Some(Color::Theme(index)));
            area.queue_draw();
        }
        if let Some((button, image)) = &parts.clear {
            check(button, color == Some(Color::None));
            image.set_visible(color == Some(Color::None));
        }
    }
}

/// El selector de GTK dentro del menú. GTK lo da por antiguo, pero no ofrece otro que se pueda
/// incluir; Leaf usa el mismo.
#[allow(deprecated)]
fn standard(pick: Rc<dyn Fn(Color)>, current: Rc<Current>) -> gtk::ColorChooserWidget {
    let chooser = gtk::ColorChooserWidget::builder().use_alpha(false).build();
    let again = {
        let pick = pick.clone();
        // Volver a elegir el último color no cambia nada para GTK, pero sí para el documento.
        move |chooser: &gtk::ColorChooserWidget, swatch: Option<gtk::Widget>| {
            // Bajo el puntero puede estar algo de dentro de la muestra.
            let swatch = std::iter::successors(swatch, |widget| widget.parent()).find(is_swatch);
            let color = chooser.rgba();
            if swatch.is_some_and(|swatch| has_color(&swatch, &color)) {
                close(chooser);
                pick(Color::Fixed(color));
            }
        }
    };
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(glib::clone!(
        #[weak]
        chooser,
        #[strong]
        current,
        #[strong]
        again,
        move |_, _, x, y| {
            current.armed.set(true);
            again(&chooser, chooser.pick(x, y, gtk::PickFlags::DEFAULT));
        }
    ));
    chooser.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        chooser,
        #[strong]
        current,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            current.armed.set(true);
            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space) {
                again(&chooser, chooser.root().and_then(|root| root.focus()));
            }
            glib::Propagation::Proceed
        }
    ));
    chooser.add_controller(keys);
    let (chosen, state) = (pick.clone(), current.clone());
    chooser.connect_rgba_notify(move |chooser| {
        if state.armed.get() && chooser.is_mapped() && !chooser.shows_editor() {
            let color = chooser.rgba();
            close(chooser);
            chosen(Color::Fixed(color));
        }
    });
    // «Personalizado» abre la ventana de color, en vez de un editor apretado en el menú.
    chooser.connect_show_editor_notify(move |chooser| {
        if !chooser.shows_editor() {
            return;
        }
        chooser.set_show_editor(false);
        let window = chooser.root().and_downcast::<gtk::Window>();
        let initial = chooser.rgba();
        close(chooser);
        let pick = pick.clone();
        glib::spawn_future_local(async move {
            let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
            if let Ok(color) = dialog.choose_rgba_future(window.as_ref(), Some(&initial)).await {
                pick(Color::Fixed(color));
            }
        });
    });
    // Las muestras a medida pueden aparecer después de crearlo. GTK marca además el último color
    // elegido en cualquier selector, que no tiene por qué ser el de la selección.
    chooser.connect_map(move |chooser| {
        shrink(chooser.upcast_ref());
        mark(chooser.upcast_ref(), &current);
    });
    shrink(chooser.upcast_ref());
    chooser
}

fn is_swatch(widget: &gtk::Widget) -> bool {
    widget.type_().name() == "GtkColorSwatch"
}

fn has_color(swatch: &gtk::Widget, color: &gdk::RGBA) -> bool {
    let bytes = |c: &gdk::RGBA| [c.red(), c.green(), c.blue()].map(|part| (part * 255.0).round() as u8);
    swatch.property::<Option<gdk::RGBA>>("rgba").is_some_and(|own| bytes(&own) == bytes(color))
}

fn swatches(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    if is_swatch(widget) {
        return vec![widget.clone()];
    }
    std::iter::successors(widget.first_child(), |child| child.next_sibling()).flat_map(|child| swatches(&child)).collect()
}

fn shrink(chooser: &gtk::Widget) {
    swatches(chooser).iter().for_each(|swatch| swatch.set_size_request(SWATCH.0, SWATCH.1));
}

/// Marca solo el color actual. No se usa `set_rgba`, que añadiría a las muestras a medida del
/// usuario cada color del documento.
fn mark(chooser: &gtk::Widget, current: &Current) {
    current.armed.set(false);
    let swatches = swatches(chooser);
    swatches.iter().for_each(|swatch| swatch.unset_state_flags(gtk::StateFlags::SELECTED));
    if let Some(Color::Fixed(color)) = current.color.get()
        && let Some(swatch) = swatches.iter().find(|swatch| has_color(swatch, &color))
    {
        swatch.set_state_flags(gtk::StateFlags::SELECTED, false);
    }
}

/// `color` da el color y si es el actual.
fn swatch(name: &str, color: impl Fn() -> (gdk::RGBA, bool) + 'static) -> (gtk::Button, gtk::DrawingArea) {
    let area = gtk::DrawingArea::builder().content_width(20).content_height(20).build();
    area.set_draw_func(move |_, cr, w, h| {
        let (color, current) = color();
        let (w, h, radius) = (f64::from(w), f64::from(h), 4.0);
        cr.new_sub_path();
        for (x, y, from) in [(w - radius, radius, -90.0_f64), (w - radius, h - radius, 0.0), (radius, h - radius, 90.0), (radius, radius, 180.0)] {
            cr.arc(x, y, radius - 0.5, from.to_radians(), (from + 90.0).to_radians());
        }
        cr.close_path();
        cr.set_source_rgb(color.red().into(), color.green().into(), color.blue().into());
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.5, 0.5, 0.5, 0.45);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        if current {
            // La misma señal que pone GTK, en blanco o en negro según el color.
            let light = 0.299 * color.red() + 0.587 * color.green() + 0.114 * color.blue() > 0.6;
            let ink = if light { 0.0 } else { 1.0 };
            cr.set_source_rgba(ink, ink, ink, 0.85);
            cr.set_line_width(2.0);
            cr.move_to(w * 0.27, h * 0.52);
            cr.line_to(w * 0.43, h * 0.68);
            cr.line_to(w * 0.74, h * 0.34);
            let _ = cr.stroke();
        }
    });
    let button = gtk::Button::builder().child(&area).accessible_role(gtk::AccessibleRole::Radio).css_classes(["flat", "posy-swatch"]).tooltip_text(name).build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    (button, area)
}

fn close(inside: &impl IsA<gtk::Widget>) {
    if let Some(popover) = inside.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
        popover.popdown();
    }
}

fn name(index: usize) -> String {
    match index {
        0 | 2 => format!("{} {}", text("Background"), index / 2 + 1),
        1 | 3 => format!("{} {}", text("Text"), index / 2 + 1),
        _ => format!("{} {}", text("Accent"), index - 3),
    }
}
