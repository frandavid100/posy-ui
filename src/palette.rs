//! Elegir un color: los diez del tema del documento con sus tonos, ninguno, o cualquier otro.
//!
//! Un color del tema se da por su sitio y su tono, no por su valor, para que el documento lo
//! guarde ligado al tema y cambie con él.
use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, glib, prelude::*};

use crate::{i18n::text, style};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Color {
    /// La opción sin color: «Automático», «Sin relleno»…
    None,
    /// `index` es el sitio en `Palette::set_theme`. `tint` va de -1 (negro) a 1 (blanco).
    Theme {
        index: usize,
        tint: f64,
    },
    Custom(gdk::RGBA),
}

/// Fondo 1, texto 1, fondo 2, texto 2 y los seis énfasis: el orden de Excel y PowerPoint.
pub type Theme = [gdk::RGBA; COLORS];

const COLORS: usize = 10;
const TONES: usize = 5;

type Shades = Rc<RefCell<Vec<(f64, gdk::RGBA)>>>;

#[derive(Clone)]
pub struct Palette {
    pub root: gtk::Box,
    grid: gtk::Grid,
    shades: Shades,
}

impl Palette {
    /// `none` es el nombre de la opción sin color. Al elegir, el menú que la contiene se cierra.
    pub fn new(none: &str, pick: impl Fn(Color) + 'static) -> Self {
        style::install();
        let pick: Rc<dyn Fn(Color)> = Rc::new(pick);
        let shades: Shades = Rc::new(RefCell::new(vec![(0.0, gdk::RGBA::WHITE); COLORS * TONES]));
        let grid = gtk::Grid::builder().halign(gtk::Align::Center).build();
        for at in 0..COLORS * TONES {
            let button = swatch(&shades, at);
            let (pick, shades) = (pick.clone(), shades.clone());
            button.connect_clicked(move |button| {
                let tint = shades.borrow()[at].0;
                close(button);
                pick(Color::Theme { index: at % COLORS, tint });
            });
            grid.attach(&button, (at % COLORS) as i32, (at / COLORS) as i32, 1, 1);
        }

        let clear = gtk::Button::builder().label(none).css_classes(["flat", "posy-row"]).build();
        let chosen = pick.clone();
        clear.connect_clicked(move |button| {
            close(button);
            chosen(Color::None);
        });
        let other = gtk::Button::builder().label(text("Other Color…")).css_classes(["flat", "posy-row"]).build();
        other.connect_clicked(move |button| {
            let window = button.root().and_downcast::<gtk::Window>();
            close(button);
            let pick = pick.clone();
            glib::spawn_future_local(async move {
                let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
                if let Ok(color) = dialog.choose_rgba_future(window.as_ref(), None).await {
                    pick(Color::Custom(color));
                }
            });
        });
        let last = gtk::Box::builder().spacing(6).homogeneous(true).build();
        last.append(&clear);
        last.append(&other);
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-palette"]).build();
        root.append(&grid);
        root.append(&last);
        Self { root, grid, shades }
    }

    /// Los colores del documento abierto. Se puede llamar cada vez: si no cambian, no hace nada.
    pub fn set_theme(&self, theme: &Theme) {
        let mut new = vec![(0.0, gdk::RGBA::WHITE); COLORS * TONES];
        for (index, color) in theme.iter().enumerate() {
            for (tone, tint) in tints(color).into_iter().enumerate() {
                new[tone * COLORS + index] = (tint, shade(color, tint));
            }
        }
        if *self.shades.borrow() == new {
            return;
        }
        for (at, (tint, _)) in new.iter().enumerate() {
            if let Some(button) = self.grid.child_at((at % COLORS) as i32, (at / COLORS) as i32) {
                let name = name(at % COLORS, *tint);
                button.set_tooltip_text(Some(&name));
                button.update_property(&[gtk::accessible::Property::Label(&name)]);
            }
        }
        self.shades.replace(new);
        let mut child = self.grid.first_child();
        while let Some(button) = child {
            if let Some(area) = button.first_child() {
                area.queue_draw();
            }
            child = button.next_sibling();
        }
    }
}

fn swatch(shades: &Shades, at: usize) -> gtk::Button {
    let area = gtk::DrawingArea::builder().content_width(20).content_height(20).build();
    let shades = shades.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let color = shades.borrow()[at].1;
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
    gtk::Button::builder().child(&area).css_classes(["flat", "posy-swatch"]).build()
}

fn close(inside: &gtk::Button) {
    if let Some(popover) = inside.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
        popover.popdown();
    }
}

fn name(index: usize, tint: f64) -> String {
    let name = match index {
        0 | 2 => format!("{} {}", text("Background"), index / 2 + 1),
        1 | 3 => format!("{} {}", text("Text"), index / 2 + 1),
        _ => format!("{} {}", text("Accent"), index - 3),
    };
    let amount = (tint.abs() * 100.0).round();
    match tint {
        0.0 => name,
        t if t > 0.0 => format!("{name}, {amount} % {}", text("lighter")),
        _ => format!("{name}, {amount} % {}", text("darker")),
    }
}

/// El color y cuatro tonos. A los muy claros y muy oscuros les tocan otros, como en Excel y
/// PowerPoint: con los corrientes, el blanco y el negro saldrían repetidos.
fn tints(color: &gdk::RGBA) -> [f64; TONES] {
    match hsl(color).2 {
        l if l > 0.99 => [0.0, -0.05, -0.15, -0.35, -0.5],
        l if l > 0.8 => [0.0, -0.1, -0.25, -0.5, -0.75],
        l if l >= 0.2 => [0.0, 0.8, 0.4, -0.25, -0.5],
        l if l >= 0.01 => [0.0, 0.75, 0.5, 0.25, 0.1],
        _ => [0.0, 0.5, 0.35, 0.15, 0.05],
    }
}

/// El tono que guardan los documentos de Office: cambia la luminosidad y deja el resto.
fn shade(color: &gdk::RGBA, tint: f64) -> gdk::RGBA {
    if tint == 0.0 {
        return *color;
    }
    let (h, s, l) = hsl(color);
    let l = if tint > 0.0 { l * (1.0 - tint) + tint } else { l * (1.0 + tint) };
    let a = s * l.min(1.0 - l);
    let part = |n: f64| {
        let k = (n + h * 12.0) % 12.0;
        (l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) as f32
    };
    gdk::RGBA::new(part(0.0), part(8.0), part(4.0), 1.0)
}

/// Matiz, saturación y luminosidad, de 0 a 1.
fn hsl(color: &gdk::RGBA) -> (f64, f64, f64) {
    let [r, g, b] = [color.red(), color.green(), color.blue()].map(f64::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los tonos habituales del énfasis 1 del tema de Office.
    #[test]
    fn office_shades() {
        let accent = gdk::RGBA::parse("#4472C4").unwrap();
        for (tint, expected) in [(0.8, [0xDA, 0xE3, 0xF3]), (0.4, [0x8F, 0xAA, 0xDC]), (-0.25, [0x2F, 0x55, 0x97]), (-0.5, [0x20, 0x38, 0x64])] {
            let c = shade(&accent, tint);
            for (got, want) in [c.red(), c.green(), c.blue()].into_iter().zip(expected) {
                assert!((got * 255.0 - want as f32).abs() <= 1.5, "{tint}: {c:?}");
            }
        }
    }

    #[test]
    fn no_repeated_shades() {
        for color in ["#FFFFFF", "#000000", "#E7E6E6", "#1F1F1F", "#4472C4"] {
            let color = gdk::RGBA::parse(color).unwrap();
            let all = tints(&color).map(|tint| shade(&color, tint).to_string());
            assert!((1..TONES).all(|i| !all[..i].contains(&all[i])), "{all:?}");
        }
    }
}
