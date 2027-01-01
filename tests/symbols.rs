mod common;

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use common::{find, settle};
use posy_ui::symbols;

#[test]
fn a_symbol_is_chosen_and_the_dialog_closes() {
    adw::init().unwrap();
    let window = adw::Window::builder().default_width(800).default_height(600).content(&gtk::Label::new(None)).build();
    window.present();
    let got = Rc::new(RefCell::new(String::new()));
    let to = got.clone();
    let dialog = symbols::show(&window, &["☺".to_string()], move |symbol| *to.borrow_mut() = symbol.to_string());
    settle();
    let button = |label: &str| find(dialog.upcast_ref(), &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.label().as_deref() == Some(label)));
    assert!(button("☺").is_some(), "los últimos usados");
    button("²").and_downcast::<gtk::Button>().unwrap().emit_clicked();
    settle();
    assert_eq!(*got.borrow(), "²");
    assert!(window.visible_dialog().is_none());

    // En una ventana estrecha caben todos, en las mismas columnas.
    let window = adw::Window::builder().default_width(360).default_height(600).build();
    window.present();
    let dialog = symbols::show(&window, &["☺".to_string()], |_| {});
    settle();
    let edges = |label: &str| {
        let symbol = find(dialog.upcast_ref(), &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.label().as_deref() == Some(label))).unwrap();
        let bounds = symbol.compute_bounds(&window).unwrap();
        (bounds.x() as i32, (bounds.x() + bounds.width()) as i32)
    };
    assert_eq!(edges("☺").0, edges("«").0);
    for symbol in "«»“”‘’„‹›".chars() {
        assert!(edges(&symbol.to_string()).1 <= window.width(), "{symbol}");
    }
}
