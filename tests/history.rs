mod common;

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use common::{find, settle};
use gtk::{gio, glib};
use posy_ui::{History, Room};

#[test]
fn history() {
    adw::init().unwrap();
    let asked = Rc::new(RefCell::new(vec![]));
    let steps = |redo: bool| match redo {
        false => vec![Some("Negrita".to_owned()), None, Some("Escribir".into()), Some("a_b".into())],
        true => vec![],
    };
    let log = asked.clone();
    let history = History::new("app.undo", "app.redo", steps, move |redo, count| log.borrow_mut().push((redo, count)));

    let group = gio::SimpleActionGroup::new();
    let actions = ["undo", "redo"].map(|name| gio::SimpleAction::new(name, None));
    actions.iter().for_each(|a| group.add_action(a));
    actions[1].set_enabled(false);
    let window = gtk::Window::builder().child(&history.root).default_width(400).default_height(300).build();
    window.insert_action_group("app", Some(&group));
    window.present();
    settle();

    let arrows: Vec<gtk::MenuButton> =
        [history.root.first_child(), history.root.last_child()].into_iter().map(|b| find(&b.unwrap(), &|w| w.is::<gtk::MenuButton>()).and_downcast().unwrap()).collect();
    assert!(arrows[0].is_sensitive());
    assert!(!arrows[1].is_sensitive(), "la lista va en gris con su acción");

    // Los nombres se leen del modelo: el idioma de la prueba no importa.
    arrows[0].popup();
    settle();
    let menu: gtk::PopoverMenu = arrows[0].popover().and_downcast().unwrap();
    assert!(menu.focus_child().is_some(), "las flechas del teclado recorren la lista");
    let model = menu.menu_model().unwrap();
    let rows: Vec<(String, u32)> = (0..model.n_items())
        .map(|i| {
            let value = |name| model.item_attribute_value(i, name, None::<&glib::VariantTy>).unwrap();
            (value("label").get().unwrap(), value("target").get().unwrap())
        })
        .collect();
    assert_eq!(rows.iter().map(|r| r.1).collect::<Vec<_>>(), [1, 3, 4], "lo escrito de seguido va en una fila");
    assert_eq!(rows[0].0, "Negrita");
    assert!(rows[2].0.starts_with("a__b (4 "), "un guion bajo no es un atajo");
    menu.activate_action("posy-history.travel", Some(&3u32.to_variant())).unwrap();
    settle();
    assert_eq!(*asked.borrow(), [(false, 3)]);
    assert!(!menu.is_visible());

    // Sin pasos pero con la acción disponible, la lista ofrece la acción.
    actions[1].set_enabled(true);
    arrows[1].popup();
    settle();
    let menu: gtk::PopoverMenu = arrows[1].popover().and_downcast().unwrap();
    assert_eq!(menu.menu_model().unwrap().n_items(), 1);
    menu.popdown();

    assert_eq!(history.menu.n_items(), 0);
    history.set_room(Room::Buttons);
    assert!(history.root.is_visible() && !arrows[0].is_visible());
    history.set_room(Room::Menu);
    assert!(!history.root.is_visible());
    assert_eq!(history.menu.n_items(), 2);
    history.set_room(Room::Full);
    assert!(arrows[0].is_visible());
    assert_eq!(history.menu.n_items(), 0);

    // Sin nada que rehacer, el mismo botón repite.
    let repeat = gio::SimpleAction::new("repeat", None);
    group.add_action(&repeat);
    let log = asked.clone();
    asked.borrow_mut().clear();
    let recent = || ["d", "c", "b", "a"].map(String::from).to_vec();
    history.set_repeat("app.repeat", recent, move |count| log.borrow_mut().push((true, count * 100)));
    let button: adw::SplitButton = history.root.last_child().and_downcast().unwrap();
    assert_eq!(button.action_name().unwrap(), "app.redo", "hasta que la app lo pida");
    history.show_repeat(true);
    assert_eq!(button.action_name().unwrap(), "app.repeat");
    arrows[1].popup();
    settle();
    let menu: gtk::PopoverMenu = arrows[1].popover().and_downcast().unwrap();
    let model = menu.menu_model().unwrap();
    let label = |i| model.item_attribute_value(i, "label", None).unwrap().get::<String>().unwrap();
    assert_eq!(model.n_items(), 4);
    assert_eq!(label(0), "d");
    assert!(label(2).starts_with("b → c → d (3 "), "en el orden en que se hicieron");
    assert!(label(3).starts_with("a → … → d (4 "));
    menu.activate_action("posy-history.travel", Some(&3u32.to_variant())).unwrap();
    settle();
    assert_eq!(*asked.borrow(), [(true, 300)]);
    let in_menu = || history.menu.item_attribute_value(1, "action", None).unwrap().get::<String>().unwrap();
    history.set_room(Room::Menu);
    assert_eq!(in_menu(), "app.repeat");
    history.show_repeat(false);
    assert_eq!(in_menu(), "app.redo");
    assert_eq!(button.action_name().unwrap(), "app.redo");
    window.destroy();
}
