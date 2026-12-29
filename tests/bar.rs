//! Hace falta una pantalla: `xvfb-run cargo test`.
use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use common::{button, find, settle};
use gtk::gio;
use posy_ui::{ElementMenu, Group, Placement, Tool, Toolbar};

mod common;

#[test]
fn toolbar() {
    adw::init().unwrap();
    let window = gtk::Window::builder().default_width(440).default_height(500).build();
    let actions = gio::SimpleActionGroup::new();
    window.insert_action_group("test", Some(&actions));
    let runs = Rc::new(Cell::new(0));
    for name in ["insert", "note"] {
        let action = gio::SimpleAction::new(name, None);
        let runs = runs.clone();
        action.connect_activate(move |_, _| runs.set(runs.get() + 1));
        actions.add_action(&action);
    }

    let table = ElementMenu::new("Tabla");
    table.insert().command("Insertar tabla", "test.insert");
    let table_button = table.button("view-grid-symbolic");
    let size = gtk::SpinButton::with_range(1.0, 99.0, 1.0);
    size.set_width_request(160);
    let wide = gtk::Button::builder().label("Siempre").width_request(220).build();
    let style = gtk::Button::with_label("Estilo");
    let bar = Toolbar::new(
        vec![
            Group::new("Texto", vec![Tool::new("wide", "", "Siempre", &wide).placed(Placement::Always), Tool::new("size", "", "Tamaño", &size)]),
            Group::new(
                "Elementos",
                vec![
                    Tool::new("table", "", "Tabla", &table_button).of("table"),
                    Tool::new("style", "", "Estilo", &style).only_of("table"),
                    Tool::button("note", "", "Nota", "test.note").placed(Placement::More),
                ],
            ),
        ],
        None,
    );
    window.set_child(Some(&bar.root));
    window.present();
    settle();
    let more = find(&bar.root, &|w| w.downcast_ref::<gtk::MenuButton>().is_some_and(|b| b.icon_name().as_deref() == Some("view-more-symbolic")));
    let more = more.and_downcast::<gtk::MenuButton>().unwrap();
    let list = more.popover().unwrap();

    let closed = Rc::new(Cell::new(0));
    let count = closed.clone();
    bar.connect_more_closed(move || count.set(count.get() + 1));

    // Lo que no cabe espera en ⋮, y lo de un elemento sin seleccionar no está en ningún sitio.
    assert!(wide.is_mapped() && !size.is_mapped() && !table_button.is_mapped());
    size.set_sensitive(false);
    more.popup();
    settle();
    assert!(size.is_mapped(), "un control se usa dentro de ⋮");
    let name = size.prev_sibling().unwrap();
    assert!(!name.is_sensitive(), "el nombre va en gris con su control");
    size.set_sensitive(true);
    assert!(name.is_sensitive());
    assert!(!size.has_focus() && size.focus_child().is_none(), "el foco empieza en una fila, no en un control");
    assert!(button(&list, "Tabla").unwrap().has_focus());
    assert!(button(&list, "Estilo").is_none());
    button(&list, "Nota").unwrap().emit_clicked();
    settle();
    assert_eq!(runs.get(), 1);
    assert!(!list.is_visible() && !size.is_mapped());

    // El menú de una herramienta que no está a la vista se abre en ⋮ y luego vuelve a su botón.
    for turn in 2..4 {
        more.popup();
        settle();
        button(&list, "Tabla").unwrap().emit_clicked();
        settle();
        assert!(table.popover.is_visible());
        button(&table.popover, "Insertar tabla").unwrap().emit_clicked();
        settle();
        assert_eq!(runs.get(), turn);
        assert_eq!(table_button.popover().as_ref(), Some(&table.popover));
        assert_eq!(more.popover().as_ref(), Some(&list));
        // Sin superficie, GTK cierra la app si el puntero sigue en el menú que se acaba de cerrar.
        assert!(table.popover.is_realized() && list.is_realized());
    }

    assert_eq!(closed.get(), 1, "pasar al menú de una herramienta no cuenta como cerrar");

    // Al seleccionar una tabla, sus herramientas pasan delante de las demás.
    bar.follow(Some("table"));
    settle();
    assert!(table_button.is_mapped() && style.is_mapped() && !size.is_mapped());
    bar.follow(None);
    settle();
    assert!(!table_button.is_mapped() && !style.is_mapped());

    // Cada herramienta se puede cambiar de sitio.
    bar.set_placement("wide", Placement::More);
    settle();
    assert!(!wide.is_mapped() && size.is_mapped() && table_button.is_mapped(), "el control ha vuelto a la barra");
    assert!(more.is_mapped());
}
