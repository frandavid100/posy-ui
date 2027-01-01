mod common;

use std::{cell::RefCell, rc::Rc};

use common::{button, find, settle};
use gtk::{glib, prelude::*};
use posy_ui::{
    cards::{Card, ago, card, options},
    thread::{Act, Content, Message, Thread},
};

fn tip(root: &impl IsA<gtk::Widget>, text: &str) -> Option<gtk::Button> {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::Button>() && w.tooltip_text().is_some_and(|t| t == text)).and_downcast()
}

fn sees(root: &impl IsA<gtk::Widget>, text: &str) -> bool {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text)).is_some()
}

#[test]
fn thread() {
    unsafe { std::env::set_var("LANGUAGE", "en") };
    adw::init().unwrap();
    let thread = Thread::new();
    let acts = Rc::new(RefCell::new(vec![]));
    thread.connect_act({
        let acts = acts.clone();
        move |act| acts.borrow_mut().push(act)
    });
    let message = |id: &str, own| Message {
        id: id.into(),
        author: format!("Author {id}"),
        text: format!("<b>Text</b> {id}"),
        own,
        more: vec![("edit", "Edit".into())],
        ..Default::default()
    };
    let content = Content {
        title: "A very long title that never fits in the width of the sidebar".into(),
        place: "Page 4".into(),
        messages: vec![message("1", false), message("2", true)],
        resolved: Some(false),
        more: vec![("delete", "Delete".into())],
        hint: Some("Reply".into()),
    };
    thread.set(content.clone());
    let window = adw::Window::builder().default_width(240).default_height(400).content(&thread.root).build();
    window.present();
    settle();
    let narrowest = thread.root.measure(gtk::Orientation::Horizontal, -1).0;
    assert!(narrowest <= 240, "ensancha el panel: {narrowest}");
    // El autor de lo propio sobra: está a la derecha y en color.
    assert!(sees(&thread.root, "Author 1") && !sees(&thread.root, "Author 2") && sees(&thread.root, "<b>Text</b> 2"));

    // Con el teclado se llega a cada mensaje, que es donde está su menú.
    thread.focus();
    settle();
    let focused = |class: &str| gtk::prelude::GtkWindowExt::focus(&window).is_some_and(|w| w.has_css_class(class));
    window.child_focus(gtk::DirectionType::TabBackward);
    assert!(focused("posy-said"), "no se llega al último mensaje");
    window.child_focus(gtk::DirectionType::TabBackward);
    assert!(focused("posy-answer"), "no se llega al mensaje anterior");

    // Lo que se está escribiendo sigue ahí cuando llega otra respuesta.
    thread.focus();
    thread.write(" Half ");
    thread.set(Content { messages: (0..12).map(|i| message(&i.to_string(), false)).collect(), ..content.clone() });
    settle();
    assert_eq!(thread.written(), "Half");
    let end = find(thread.root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::ScrolledWindow>()).and_downcast::<gtk::ScrolledWindow>().unwrap().vadjustment();
    assert!(end.upper() > end.page_size() && end.value() + end.page_size() >= end.upper() - 1.0, "no se ve lo último");
    tip(&thread.root, "Send").unwrap().emit_clicked();
    tip(&thread.root, "Go to This Place").unwrap().emit_clicked();
    tip(&thread.root, "Mark as Resolved").unwrap().emit_clicked();
    tip(&thread.root, "Back").unwrap().emit_clicked();
    assert_eq!(acts.take(), [Act::Send("Half".into()), Act::Go, Act::Resolve(true), Act::Back]);
    assert_eq!(thread.written(), "");

    // Resolverlo desde fuera no avisa de nuevo.
    thread.set(Content { resolved: Some(true), ..content.clone() });
    assert!(tip(&thread.root, "Reopen").is_some() && sees(&thread.root, "Resolved") && acts.borrow().is_empty());
    let bubble = find(thread.root.upcast_ref(), &|w| w.has_css_class("posy-said")).unwrap();
    bubble.activate_action("thread.edit", None).unwrap();
    find(thread.root.upcast_ref(), &|w| w.is::<gtk::MenuButton>()).unwrap().activate_action("thread.delete", None).unwrap();
    settle();
    assert_eq!(acts.take(), [Act::DoTo("2".into(), "edit"), Act::Do("delete")]);

    // Sin permiso para cambiar nada, solo se lee.
    thread.set(Content { resolved: None, more: vec![], hint: None, ..content });
    settle();
    assert!(tip(&thread.root, "Send").is_none() && tip(&thread.root, "Mark as Resolved").is_none());

    // Las tarjetas de la lista.
    let (root, go) = card(&Card { title: "Ana", text: "Text", details: &["", "2 replies"], ..Default::default() });
    let choices = options(&root, &["Accept", "Reject"]);
    adw::prelude::AdwWindowExt::set_content(&window, Some(&root));
    settle();
    assert!(go.is_mapped() && sees(&root, "2 replies") && button(&root, "Reject") == Some(choices[1].clone()));
    assert!(choices[0].compute_bounds(&root).unwrap().y() < choices[1].compute_bounds(&root).unwrap().y());

    let now = glib::DateTime::now_local().unwrap();
    assert_eq!(ago(&now).unwrap(), "now");
    assert_eq!(ago(&now.add_days(-3).unwrap()).unwrap(), "3 days ago");
    assert_eq!(ago(&now.add_days(-1).unwrap()).unwrap(), "yesterday");
    assert!(!ago(&now.add_days(-40).unwrap()).unwrap().contains("ago"));
}
