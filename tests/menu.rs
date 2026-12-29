//! Hace falta una pantalla: `xvfb-run cargo test`. GTK solo admite un hilo, así que va en una prueba.
use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use gtk::{gio, glib};
use posy_ui::ElementMenu;

fn settle() {
    let done = Rc::new(Cell::new(false));
    let end = done.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || end.set(true));
    while !done.get() {
        glib::MainContext::default().iteration(true);
    }
}

fn find(root: &gtk::Widget, test: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if test(root) {
        return Some(root.clone());
    }
    std::iter::successors(root.first_child(), |w| w.next_sibling()).find_map(|w| find(&w, test))
}

/// La fila cuyo primer texto es `text`.
fn button(menu: &ElementMenu, text: &str) -> gtk::Button {
    let label = |w: &gtk::Widget| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text);
    let row = |w: &gtk::Widget| w.is::<gtk::Button>() && find(w, &label).is_some();
    find(menu.popover.upcast_ref(), &row).and_downcast().unwrap_or_else(|| panic!("no está «{text}»"))
}

#[test]
fn element_menu() {
    adw::init().unwrap();
    let window = gtk::Window::builder().default_width(600).default_height(500).build();
    let actions = gio::SimpleActionGroup::new();
    window.insert_action_group("test", Some(&actions));
    let edit = gio::SimpleAction::new("edit", None);
    edit.set_enabled(false);
    let header = gio::SimpleAction::new_stateful("header", None, &false.to_variant());
    let insert = gio::SimpleAction::new("insert", None);
    let (edited, inserted) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (e, i) = (edited.clone(), inserted.clone());
    edit.connect_activate(move |_, _| e.set(e.get() + 1));
    insert.connect_activate(move |_, _| i.set(i.get() + 1));
    [&edit, &header, &insert].into_iter().for_each(|a| actions.add_action(a));

    let menu = ElementMenu::new("Tabla");
    menu.submenu("Filas").command("Borrar fila", "test.edit");
    let switch = menu.submenu("Opciones").switch("Encabezado", "test.header");
    menu.submenu("Vacío");
    menu.insert().command("Insertar tabla", "test.insert");
    let open = menu.button("view-grid-symbolic");
    window.set_child(Some(&open));
    window.present();
    settle();
    open.popup();
    settle();

    assert!(!button(&menu, "Filas").is_sensitive(), "sin nada utilizable, en gris");
    assert!(!button(&menu, "Vacío").is_sensitive());
    assert!(button(&menu, "Opciones").is_sensitive());
    edit.set_enabled(true);
    settle();
    assert!(button(&menu, "Filas").is_sensitive(), "se activa también con el menú abierto");

    button(&menu, "Opciones").emit_clicked();
    settle();
    assert!(button(&menu, "Insertar tabla").is_mapped(), "insertar se ve dentro de un submenú");
    assert!(!button(&menu, "Filas").is_mapped());
    switch.activate();
    settle();
    assert_eq!(header.state().and_then(|s| s.get()), Some(true));
    assert!(menu.popover.is_visible(), "un interruptor no cierra el menú");

    let back = find(menu.popover.upcast_ref(), &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.icon_name().as_deref() == Some("go-previous-symbolic")));
    back.and_downcast::<gtk::Button>().unwrap().emit_clicked();
    settle();
    assert!(button(&menu, "Filas").is_mapped());

    button(&menu, "Filas").emit_clicked();
    settle();
    button(&menu, "Borrar fila").emit_clicked();
    settle();
    assert_eq!(edited.get(), 1);
    assert!(!menu.popover.is_visible(), "una orden cierra el menú");
    open.popup();
    settle();
    assert!(button(&menu, "Filas").is_mapped(), "vuelve a abrirse por la lista");
    button(&menu, "Insertar tabla").emit_clicked();
    settle();
    assert_eq!(inserted.get(), 1);
}
