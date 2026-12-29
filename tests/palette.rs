mod common;

use std::{cell::RefCell, rc::Rc};

use common::settle;
use gtk::{gdk, prelude::*};
use posy_ui::{Color, ElementMenu, Palette};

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
    let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
    row.append(&fill.root);
    row.append(&text.root);
    let window = gtk::Window::builder().child(&row).build();
    window.present();
    settle();
    assert!(common::button(&fill.root, "Sin relleno").is_some());
    assert_eq!(text.root.observe_children().n_items() + 1, fill.root.observe_children().n_items());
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

    // En un menú no hay nada hasta abrirlo, y entonces está todo, aunque el submenú no se vea.
    let menu = ElementMenu::new("Tabla");
    let page = menu.submenu("Color");
    let log = picked.clone();
    let late = Palette::new("Sin relleno", move |color| log.borrow_mut().push(color));
    late.set_current(Some(Color::Fixed(blue)));
    page.widget(&late.root);
    let button = menu.button("view-grid-symbolic");
    row.append(&button);
    settle();
    assert!(late.root.first_child().is_none(), "nadie lo ha abierto");
    menu.refresh();
    button.popup();
    assert_eq!(marked(late.root.upcast_ref()), [blue], "lo marcado antes de crearla");
    let width = menu.popover.measure(gtk::Orientation::Horizontal, -1).1;
    settle();
    let go = common::button(&menu.popover, "Color").unwrap();
    assert!(go.is_sensitive() && go.has_focus(), "el teclado empieza en el submenú, aunque su paleta estuviera vacía");
    go.emit_clicked();
    settle();
    assert!(late.root.is_mapped());
    assert_eq!(menu.popover.measure(gtk::Orientation::Horizontal, -1).1, width, "el menú no cambia de ancho");
    assert_eq!(late.root.observe_children().n_items(), 4);
    common::button(&late.root, "Sin relleno").unwrap().emit_clicked();
    settle();
    assert_eq!(*picked.borrow(), [Color::None]);
    button.popup();
    settle();
    assert_eq!(late.root.observe_children().n_items(), 4, "se crea una sola vez");
    menu.popover.popdown();
    window.destroy();
}
