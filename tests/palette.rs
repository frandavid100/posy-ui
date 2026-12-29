mod common;

use std::{cell::RefCell, rc::Rc};

use common::settle;
use gtk::{gdk, prelude::*};
use posy_ui::{Color, Palette};

fn marked(widget: &gtk::Widget) -> Vec<gdk::RGBA> {
    if widget.type_().name() == "GtkColorSwatch" {
        let on = widget.state_flags().contains(gtk::StateFlags::SELECTED);
        return on.then(|| widget.property("rgba")).into_iter().collect();
    }
    std::iter::successors(widget.first_child(), |child| child.next_sibling()).flat_map(|child| marked(&child)).collect()
}

#[test]
fn palette() {
    gtk::init().unwrap();
    let picked = Rc::new(RefCell::new(vec![]));
    let log = picked.clone();
    let fill = Palette::new("Sin relleno", move |color| log.borrow_mut().push(color));
    let text = Palette::new(None, |_| {});
    assert!(common::button(&fill.root, "Sin relleno").is_some());
    assert_eq!(text.root.observe_children().n_items() + 1, fill.root.observe_children().n_items());
    let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
    row.append(&fill.root);
    row.append(&text.root);
    let window = gtk::Window::builder().child(&row).build();
    window.present();
    settle();
    assert!(marked(fill.root.upcast_ref()).is_empty(), "sin color actual no hay marca");

    let (blue, red) = (gdk::RGBA::parse("#3584e4").unwrap(), gdk::RGBA::parse("#e01b24").unwrap());
    fill.set_current(Some(Color::Fixed(blue)));
    assert_eq!(marked(fill.root.upcast_ref()), [blue]);
    assert!(marked(text.root.upcast_ref()).is_empty(), "cada paleta marca lo suyo");
    fill.set_current(Some(Color::Fixed(red)));
    assert_eq!(marked(fill.root.upcast_ref()), [red]);

    // Un color que no está en el selector, uno del tema o ninguno: ahí, sin marca ni muestras nuevas.
    for color in [Some(Color::Fixed(gdk::RGBA::parse("#123456").unwrap())), Some(Color::Theme(4)), Some(Color::None), None] {
        fill.set_current(Some(Color::Fixed(blue)));
        fill.set_current(color);
        assert!(marked(fill.root.upcast_ref()).is_empty());
        let check = common::find(fill.root.upcast_ref(), &|w| w.downcast_ref::<gtk::Image>().is_some_and(|i| i.icon_name().as_deref() == Some("object-select-symbolic")));
        assert_eq!(check.unwrap().is_visible(), color == Some(Color::None), "la opción sin color se marca con su señal");
    }
    fill.set_current(Some(Color::Fixed(red)));
    window.set_visible(false);
    window.present();
    settle();
    assert_eq!(marked(fill.root.upcast_ref()), [red], "la marca sigue al volver a abrir");
    assert!(picked.borrow().is_empty(), "marcar no es elegir");
    window.destroy();
}
