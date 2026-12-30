mod common;

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use common::{find, settle};
use posy_ui::{Group, LossesButton, Placement, Tool, Toolbar};

fn all<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Vec<T> {
    let mut found: Vec<T> = root.downcast_ref::<T>().cloned().into_iter().collect();
    found.extend(std::iter::successors(root.first_child(), |w| w.next_sibling()).flat_map(|w| all::<T>(&w)));
    found
}

#[test]
fn customize() {
    adw::init().unwrap();
    let make = || {
        let tool = |id, name: &str| Tool::button(id, "view-grid-symbolic", name, "test.run");
        let tools = vec![tool("a", "A").placed(Placement::Always), tool("b", "B <i>"), tool("c", "C").placed(Placement::More), tool("own", "Propia").only_of("table")];
        Toolbar::new(vec![Group::new("Uno & dos", tools), Group::new("Tabla", vec![tool("style", "Estilo").only_of("table")])], None)
    };
    let (bar, other) = (make(), make());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&bar.root);
    content.append(&other.root);
    let losses = LossesButton::new("test.copy");
    content.append(&losses.root);
    let window = adw::Window::builder().default_width(700).default_height(700).content(&content).build();
    window.present();
    settle();
    let shown = |bar: &Toolbar| -> Vec<String> {
        let buttons = all::<gtk::Button>(&bar.root).into_iter().filter(|b| b.is_mapped() && b.action_name().is_some());
        buttons.map(|b| b.tooltip_text().unwrap().to_string()).collect()
    };
    let more = |bar: &Toolbar| all::<gtk::MenuButton>(&bar.root).pop().unwrap();
    assert_eq!(shown(&bar), ["A", "B <i>"]);

    // Lo guardado, con una herramienta que ya no existe y sin nombrar las nuevas.
    let saved = Rc::new(RefCell::new(String::new()));
    for bar in [&bar, &other] {
        let saved = saved.clone();
        bar.set_customizable("b=always;old=room;a=raro", move |now| *saved.borrow_mut() = now.into());
    }
    settle();
    assert_eq!(shown(&bar), ["B <i>", "A"]);
    assert!(saved.borrow().is_empty(), "leer lo guardado no es cambiarlo");

    // La ventana, desde ⋮.
    more(&bar).popup();
    settle();
    all::<gtk::Button>(more(&bar).popover().unwrap().upcast_ref()).pop().unwrap().emit_clicked();
    settle();
    let dialog = window.visible_dialog().unwrap();
    let row = |title: &str| all::<adw::ActionRow>(dialog.upcast_ref()).into_iter().find(|r| r.title() == title);
    let place = |title: &str| find(row(title).unwrap().upcast_ref(), &|w| w.is::<gtk::DropDown>()).and_downcast::<gtk::DropDown>().unwrap();
    assert!(row("Propia").is_none() && row("Estilo").is_none(), "lo que sale con su elemento no se coloca");
    let titles: Vec<_> = all::<adw::PreferencesGroup>(dialog.upcast_ref()).iter().map(|g| g.title()).filter(|t| !t.is_empty()).collect();
    // `title` devuelve lo que se ve o lo escrito, según la versión de libadwaita.
    assert_eq!(titles.len(), 1, "sin grupos vacíos: {titles:?}");
    assert!(all::<gtk::Label>(dialog.upcast_ref()).iter().any(|l| l.is_mapped() && l.text() == "Uno & dos"));
    assert_eq!(place("B <i>").selected(), 0);

    // Sacarla de «En más opciones» la pone detrás de las que ya están, en todas las barras.
    place("C").set_selected(1);
    settle();
    assert_eq!(*saved.borrow(), "b=always;a=always;c=room;own=room;style=room");
    assert_eq!(shown(&bar), ["B <i>", "A", "C"]);
    assert_eq!(shown(&other), shown(&bar));
    assert!(row("C").unwrap().has_focus() || row("C").unwrap().focus_child().is_some());

    // El orden, con el teclado.
    let press = |title: &str, key: gtk::gdk::Key| {
        let row = row(title).unwrap();
        let controllers = row.observe_controllers();
        let keys = controllers.into_iter().filter_map(|c| c.unwrap().downcast::<gtk::EventControllerKey>().ok());
        keys.for_each(|keys| {
            keys.emit_by_name::<bool>("key-pressed", &[&key, &0u32, &gtk::gdk::ModifierType::ALT_MASK]);
        });
        settle();
    };
    press("C", gtk::gdk::Key::Up);
    assert_eq!(shown(&bar), ["B <i>", "C", "A"]);
    press("B <i>", gtk::gdk::Key::Up);
    press("A", gtk::gdk::Key::Down);
    assert_eq!(shown(&bar), ["B <i>", "C", "A"], "en los extremos no pasa nada");
    press("B <i>", gtk::gdk::Key::Down);
    assert_eq!(shown(&other), ["C", "B <i>", "A"]);
    place("A").set_selected(2);
    settle();
    assert_eq!(shown(&bar), ["C", "B <i>"]);
    assert!(saved.borrow().contains("a=more"));
    let focus = GtkWindowExt::focus(&window).unwrap();
    assert!(focus.ancestor(adw::ExpanderRow::static_type()).is_some(), "el foco sigue a la herramienta");
    dialog.force_close();
    settle();

    assert!(!losses.root.is_visible());
    losses.show("Se pierden:", &["Una".into(), "Otra".into()]);
    losses.root.popup();
    settle();
    let popover = losses.root.popover().unwrap();
    assert!(all::<gtk::Label>(popover.upcast_ref()).iter().any(|l| l.is_mapped() && l.label() == "• Una\n• Otra"));
    losses.hide();
    settle();
    assert!(!losses.root.is_visible() && !popover.is_visible());
    window.destroy();
}
