//! Elegir un color: los diez del tema del documento, los de GNOME, ninguno, o cualquier otro.
//!
//! Un color del tema se da por su sitio, no por su valor, para que el documento lo guarde ligado
//! al tema y cambie con él. El selector de GTK no sabe hacerlo: solo devuelve el valor.
use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, glib, prelude::*};

use crate::{i18n::text, style};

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

/// La paleta de GNOME, en el orden y con los valores del selector de GTK: una columna por color.
const GNOME: [(&str, [&str; 5]); 9] = [
    ("Blue", ["#99C1F1", "#62A0EA", "#3584E4", "#1C71D8", "#1A5FB4"]),
    ("Green", ["#8FF0A4", "#57E389", "#33D17A", "#2EC27E", "#26A269"]),
    ("Yellow", ["#F9F06B", "#F8E45C", "#F6D32D", "#F5C211", "#E5A50A"]),
    ("Orange", ["#FFBE6F", "#FFA348", "#FF7800", "#E66100", "#C64600"]),
    ("Red", ["#F66151", "#ED333B", "#E01B24", "#C01C28", "#A51D2D"]),
    ("Purple", ["#DC8ADD", "#C061CB", "#9141AC", "#813D9C", "#613583"]),
    ("Brown", ["#CDAB8F", "#B5835A", "#986A44", "#865E3C", "#63452C"]),
    ("Light", ["#FFFFFF", "#F6F5F4", "#DEDDDA", "#C0BFBC", "#9A9996"]),
    ("Dark", ["#77767B", "#5E5C64", "#3D3846", "#241F31", "#000000"]),
];

#[derive(Clone)]
pub struct Palette {
    pub root: gtk::Box,
    areas: Vec<gtk::DrawingArea>,
    theme: Rc<RefCell<Theme>>,
}

impl Palette {
    /// `none` es el nombre de la opción sin color. Al elegir, el menú que la contiene se cierra.
    pub fn new(none: &str, pick: impl Fn(Color) + 'static) -> Self {
        style::install();
        let pick: Rc<dyn Fn(Color)> = Rc::new(pick);
        let choose = |button: &gtk::Button, color: Color| {
            let pick = pick.clone();
            button.connect_clicked(move |button| {
                close(button);
                pick(color);
            });
        };
        let theme = Rc::new(RefCell::new([gdk::RGBA::WHITE; 10]));
        let mut areas = Vec::new();
        let row = gtk::Box::builder().homogeneous(true).build();
        for index in 0..theme.borrow().len() {
            let colors = theme.clone();
            let (button, area) = swatch(&name(index), move || colors.borrow()[index]);
            choose(&button, Color::Theme(index));
            row.append(&button);
            areas.push(area);
        }
        let grid = gtk::Grid::builder().column_homogeneous(true).build();
        for (col, (hue, colors)) in GNOME.into_iter().enumerate() {
            for (line, color) in colors.into_iter().enumerate() {
                let color = gdk::RGBA::parse(color).expect("la paleta está bien escrita");
                let (button, _) = swatch(&format!("{} {}", text(hue), line + 1), move || color);
                choose(&button, Color::Fixed(color));
                grid.attach(&button, col as i32, line as i32, 1, 1);
            }
        }

        let clear = gtk::Button::builder().label(none).css_classes(["flat", "posy-row"]).build();
        choose(&clear, Color::None);
        let other = gtk::Button::builder().label(text("Other Color…")).css_classes(["flat", "posy-row"]).build();
        other.connect_clicked(move |button| {
            let window = button.root().and_downcast::<gtk::Window>();
            close(button);
            let pick = pick.clone();
            glib::spawn_future_local(async move {
                let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
                if let Ok(color) = dialog.choose_rgba_future(window.as_ref(), None).await {
                    pick(Color::Fixed(color));
                }
            });
        });
        let last = gtk::Box::builder().spacing(6).homogeneous(true).build();
        last.append(&clear);
        last.append(&other);
        let caption = |label: &str| gtk::Label::builder().label(label).xalign(0.0).css_classes(["dim-label", "caption-heading", "posy-caption"]).build();
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).css_classes(["posy-palette"]).build();
        root.append(&caption(text("Theme Colors")));
        root.append(&row);
        root.append(&caption(text("GNOME Colors")));
        root.append(&grid);
        root.append(&last);
        Self { root, areas, theme }
    }

    /// Los colores del documento abierto. Se puede llamar cada vez: si no cambian, no hace nada.
    pub fn set_theme(&self, theme: &Theme) {
        if self.theme.replace(*theme) != *theme {
            self.areas.iter().for_each(|area| area.queue_draw());
        }
    }
}

fn swatch(name: &str, color: impl Fn() -> gdk::RGBA + 'static) -> (gtk::Button, gtk::DrawingArea) {
    let area = gtk::DrawingArea::builder().content_width(20).content_height(20).build();
    area.set_draw_func(move |_, cr, w, h| {
        let color = color();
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
    });
    let button = gtk::Button::builder().child(&area).css_classes(["flat", "posy-swatch"]).tooltip_text(name).build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    (button, area)
}

fn close(inside: &gtk::Button) {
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
