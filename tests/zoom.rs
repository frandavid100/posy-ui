mod common;

use std::{cell::RefCell, rc::Rc};

use common::{button, find, settle};
use gtk::{gio, glib, prelude::*};
use posy_ui::Zoom;

#[test]
fn zoom() {
    gtk::init().unwrap();
    let zoom = Zoom::new("app.less", "app.more", &[("Ajustar", "app.zoom(0)")], |percent| format!("app.zoom({percent})"));
    let menu = gio::Menu::new();
    menu.append_item(&Zoom::item());
    menu.append(Some("Guardar una copia de este documento"), Some("app.less"));
    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    zoom.attach(&popover);

    let done = Rc::new(RefCell::new(vec![]));
    let group = gio::SimpleActionGroup::new();
    for (name, kind) in [("less", None), ("more", None), ("zoom", Some(glib::VariantTy::INT32))] {
        let action = gio::SimpleAction::new(name, kind);
        let done = done.clone();
        action.connect_activate(move |action, value| done.borrow_mut().push((action.name().to_string(), value.and_then(|v| v.get::<i32>()))));
        group.add_action(&action);
    }
    let open = gtk::MenuButton::builder().popover(&popover).build();
    let window = gtk::Window::builder().child(&open).default_width(400).default_height(500).build();
    window.insert_action_group("app", Some(&group));
    window.present();
    settle();
    open.popup();
    settle();
    assert!(zoom.root.is_mapped());

    zoom.set(87.6);
    let level = zoom.root.clone();
    assert!(button(&level, "88 %").is_some());
    level.popup();
    settle();
    let list = level.popover().unwrap();
    assert!((list.width() - level.width()).abs() <= 2, "la lista mide lo que su botón: {} {}", list.width(), level.width());
    let more = find(list.upcast_ref(), &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.action_name().as_deref() == Some("app.more"))).and_downcast::<gtk::Button>().unwrap();
    more.emit_clicked();
    more.emit_clicked();
    settle();
    assert!(list.is_visible(), "los pasos se pueden repetir");
    button(&list, "150 %").unwrap().emit_clicked();
    settle();
    assert!(!list.is_visible() && popover.is_visible(), "elegir cierra la lista, no el menú");
    level.popup();
    button(&list, "Ajustar").unwrap().emit_clicked();
    let done: Vec<_> = done.borrow().iter().map(|(name, value)| (name.clone(), *value)).collect();
    assert_eq!(done, [("more".into(), None), ("more".into(), None), ("zoom".into(), Some(150)), ("zoom".into(), Some(0))]);
    window.destroy();
}
