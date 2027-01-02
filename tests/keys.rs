//! Con el teclado de verdad: lo que no se ve al llamar a las funciones.
#![cfg(target_os = "linux")]
mod common;
#[path = "common/real.rs"]
mod real;

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use common::settle;
use gtk::gdk;
use posy_ui::{access, symbols};
use real::{Real, wait};

#[test]
fn keys() {
    adw::init().unwrap();
    settle();
    let keyboard = Real::new();
    let zone = |name: &str| {
        let zone = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zone.append(&gtk::Button::with_label(name));
        zone.upcast::<gtk::Widget>()
    };
    let zones = [zone("Uno"), zone("Dos")];
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    zones.iter().for_each(|zone| content.append(zone));
    let window = adw::Window::builder().content(&content).default_width(800).default_height(600).build();
    access::cycle_zones(&window, move || zones.to_vec());
    window.present();
    keyboard.go((400, 300));
    wait(300);
    let focus = || gtk::prelude::GtkWindowExt::focus(&window).unwrap();

    // Al pasar de zona con F6 se ve qué tiene el foco, sin tener que pulsar Tab.
    window.set_focus_visible(false);
    let before = focus();
    keyboard.key(gdk::Key::F6);
    assert_ne!(focus(), before);
    assert!(focus().state_flags().contains(gtk::StateFlags::FOCUS_VISIBLE));

    // Un símbolo se elige con las flechas y con Intro.
    let chosen = Rc::new(RefCell::new(String::new()));
    let to = chosen.clone();
    symbols::show(&window, &["☺".to_string()], move |symbol| *to.borrow_mut() = symbol.to_string());
    wait(500);
    for key in [gdk::Key::Tab, gdk::Key::Tab, gdk::Key::Right, gdk::Key::Right] {
        keyboard.key(key);
    }
    let on = focus().downcast::<gtk::Button>().unwrap().label().unwrap();
    assert!(!["☺", "«"].contains(&on.as_str()), "las flechas no se mueven: {on}");
    keyboard.key(gdk::Key::Return);
    wait(300);
    assert_eq!(*chosen.borrow(), on);
    assert!(window.visible_dialog().is_none());
}
