//! Hace falta una pantalla: `xvfb-run cargo test`. GTK solo admite un hilo, así que va en una prueba.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use common::{find, settle};
use gtk::gio;
use posy_ui::{ElementMenu, LazyMenu, Page, Palette, menu::set_lazy_menu_model};

mod common;

fn button(menu: &ElementMenu, text: &str) -> gtk::Button {
    common::button(&menu.popover, text).unwrap_or_else(|| panic!("no está «{text}»"))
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
    let filled = menu.submenu("Al abrir");
    menu.popover.connect_show(move |_| {
        filled.callback("Diseño", || {});
    });
    menu.insert().command("Insertar tabla", "test.insert");
    let open = menu.button("view-grid-symbolic");
    window.set_child(Some(&open));
    window.present();
    settle();
    open.popup();
    settle();

    assert!(!button(&menu, "Filas").is_sensitive(), "sin nada utilizable, en gris");
    assert!(!button(&menu, "Vacío").is_sensitive());
    assert!(button(&menu, "Al abrir").is_sensitive(), "un submenú se puede llenar al abrir");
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

    // El mismo menú, creado al abrirlo.
    edit.set_enabled(false);
    let lazy = LazyMenu::new("Tabla", |menu| {
        menu.submenu("Filas").command("Borrar fila", "test.edit");
        menu.submenu("Opciones").switch("Encabezado", "test.header");
        menu.insert().command("Insertar tabla", "test.insert");
    });
    let open = lazy.button("view-grid-symbolic");
    window.set_child(Some(&open));
    settle();
    assert!(lazy.popover.child().is_none(), "no se crea antes de tiempo");
    let inside = |text| common::button(&lazy.popover, text).unwrap_or_else(|| panic!("no está «{text}»"));
    open.popup();
    settle();
    assert!(!inside("Filas").is_sensitive() && inside("Opciones").is_sensitive(), "en gris desde la primera vez");
    assert!(inside("Insertar tabla").is_mapped(), "lo de insertar se ve la primera vez");
    assert!(lazy.popover.focus_child().is_some(), "el teclado está dentro");
    let size = (lazy.popover.width(), lazy.popover.height());
    inside("Insertar tabla").emit_clicked();
    settle();
    assert_eq!(inserted.get(), 2);
    open.popup();
    settle();
    assert_eq!((lazy.popover.width(), lazy.popover.height()), size, "no cambia de tamaño al volver a abrirlo");
    lazy.popover.popdown();

    // Lo que la app prepara al abrirlo cuenta también la primera vez, lo haga dentro o fuera.
    let (times, late) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(None::<Page>)));
    let (counted, page) = (times.clone(), late.clone());
    let lazy = LazyMenu::new("Forma", move |menu| {
        menu.submenu("Color").widget(&Palette::new("Sin relleno", |_| {}).root);
        let recent = menu.submenu("Recientes");
        menu.connect_opening(move || {
            if counted.replace(counted.get() + 1) == 0 {
                recent.callback("Círculo", || {});
            }
        });
        page.replace(Some(menu.submenu("Del documento")));
    });
    lazy.popover.connect_show(move |_| {
        if let Some(page) = late.take() {
            page.callback("Estrella", || {});
        }
    });
    let open = lazy.button("view-grid-symbolic");
    window.set_child(Some(&open));
    settle();
    let inside = |text| common::button(&lazy.popover, text).unwrap_or_else(|| panic!("no está «{text}»"));
    for turn in 1..3 {
        open.popup();
        settle();
        for entry in ["Color", "Recientes", "Del documento"] {
            assert!(inside(entry).is_sensitive(), "«{entry}», en gris la vez {turn}");
        }
        assert_eq!(times.get(), turn);
        let width = lazy.popover.width();
        inside("Color").grab_focus();
        inside("Color").emit_clicked();
        settle();
        let focus = gtk::prelude::GtkWindowExt::focus(&window).expect("se pierde el foco");
        assert!(focus.is_ancestor(&lazy.popover) && inside("Sin relleno").is_mapped());
        assert_eq!(lazy.popover.width(), width, "no cambia de ancho al entrar en la paleta");
        lazy.popover.popdown();
        settle();
    }

    let model = gio::Menu::new();
    model.append(Some("Insertar"), Some("test.insert"));
    let open = gtk::MenuButton::new();
    set_lazy_menu_model(&open, &model);
    window.set_child(Some(&open));
    settle();
    let item = || find(open.popover().unwrap().upcast_ref(), &|w| w.css_name() == "modelbutton" && w.is_mapped());
    assert!(item().is_none());
    open.popup();
    settle();
    assert!(item().is_some_and(|item| item.is_sensitive()), "con sus filas la primera vez");
}
