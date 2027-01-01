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
}
