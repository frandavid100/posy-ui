//! Hace falta una pantalla: `xvfb-run cargo test`.
use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use common::{button, find, settle};
use gtk::gio;
use posy_ui::{ElementMenu, Group, LazyMenu, Placement, Tool, Toolbar};

mod common;

#[test]
fn toolbar() {
    adw::init().unwrap();
    // Un menú que se crea al abrirlo se porta igual.
    [false, true].into_iter().for_each(check);
}

fn check(lazy: bool) {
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

    let fill = |table: &ElementMenu| {
        table.insert().command("Insertar tabla", "test.insert");
    };
    let (table, table_button) = if lazy {
        let menu = LazyMenu::new("Tabla", fill);
        (menu.popover.clone(), menu.button("view-grid-symbolic"))
    } else {
        let menu = ElementMenu::new("Tabla");
        fill(&menu);
        (menu.popover.clone(), menu.button("view-grid-symbolic"))
    };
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
        assert!(table.is_visible());
        button(&table, "Insertar tabla").unwrap().emit_clicked();
        settle();
        assert_eq!(runs.get(), turn);
        assert_eq!(table_button.popover().as_ref(), Some(&table));
        assert_eq!(more.popover().as_ref(), Some(&list));
        // Sin superficie, GTK cierra la app si el puntero sigue en el menú que se acaba de cerrar.
        assert!(table.is_realized() && list.is_realized());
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

    // Por su nombre se abre igual, esté donde esté.
    bar.follow(None);
    window.set_default_size(440, 500);
    settle();
    bar.set_placement("table", Placement::More);
    bar.set_placement("size", Placement::More);
    settle();
    let table_menu: gtk::Popover = table.clone().upcast();
    let before = (runs.get(), closed.get());
    assert!(bar.open("table"));
    settle();
    assert!(table_menu.is_visible() && !list.is_visible(), "se abre su menú, no el de ⋮");
    assert!(bar.open("table"), "ya estaba abierto");
    settle();
    assert!(table_menu.is_visible());
    assert!(bar.open("size"), "con otro menú abierto");
    settle();
    assert!(!table_menu.is_visible() && size.is_mapped());
    assert!(size.focus_child().is_some(), "el foco va al control");
    assert!(bar.open("table"), "con ⋮ abierto");
    settle();
    assert!(table_menu.is_visible() && !list.is_visible() && !size.is_mapped());
    assert_eq!(closed.get(), before.1, "pasar de una herramienta a otra no cuenta como cerrar");
    table_menu.popdown();
    settle();
    assert_eq!(table_button.popover().as_ref(), Some(&table_menu));
    assert_eq!(more.popover().as_ref(), Some(&list));
    assert!(bar.open("note"));
    assert_eq!(runs.get(), before.0 + 1, "un botón se pulsa");
    assert!(!bar.open("style"), "no hay ninguna tabla seleccionada");
    assert!(!bar.open("nada"));
    table_button.set_sensitive(false);
    assert!(!bar.open("table"), "está en gris");
    table_button.set_sensitive(true);

    // Con la barra llena, primero se desplaza hasta ella.
    bar.set_placement("wide", Placement::Always);
    bar.set_placement("table", Placement::Always);
    wide.set_width_request(600);
    settle();
    let view = find(&bar.root, &|w| w.is::<gtk::Viewport>()).unwrap();
    let hidden = |place: gtk::graphene::Rect| place.x() + place.width() > view.width() as f32 + 1.0;
    assert!(hidden(table_button.compute_bounds(&view).unwrap()), "no cabe");
    assert!(bar.open("table"));
    settle();
    assert!(table_menu.is_visible() && table_button.popover().as_ref() == Some(&table_menu), "a la vista, en su botón");
    assert!(!hidden(table_button.compute_bounds(&view).unwrap()), "la barra se desplaza hasta ella");
    assert!(bar.open("size"));
    settle();
    assert!(!table_menu.is_visible() && size.is_mapped());
    list.popdown();
    settle();
}
