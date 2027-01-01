mod common;

use std::{cell::RefCell, rc::Rc};

use common::{button, find, settle};
use gtk::prelude::*;
use posy_ui::{
    Sidebar, View,
    assistant::{Act, Assistant, Composer, Decision, Proposal},
};

/// Todo lo que se lee, en orden.
fn read(root: &impl IsA<gtk::Widget>) -> String {
    let all = RefCell::new(vec![]);
    find(root.upcast_ref(), &|w| {
        if let Some(label) = w.downcast_ref::<gtk::Label>().filter(|l| l.is_mapped()) {
            all.borrow_mut().push(label.text().to_string());
        }
        false
    });
    all.take().join("|")
}

fn tip(root: &impl IsA<gtk::Widget>, text: &str) -> Option<gtk::Button> {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::Button>() && w.tooltip_text().is_some_and(|t| t == text)).and_downcast()
}

/// La de un cambio sin contestar: las demás están ocultas.
fn option(root: &gtk::Box, text: &str) -> gtk::Button {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::Button>() && w.first_child().and_downcast::<gtk::Label>().is_some_and(|l| l.label() == text)).and_downcast().unwrap()
}

#[test]
fn assistant() {
    unsafe { std::env::set_var("LANGUAGE", "en") };
    adw::init().unwrap();
    let sidebar = Sidebar::new("Sheets");
    sidebar.set_pages(&gtk::Label::new(Some("miniaturas")));
    let window = adw::Window::builder().default_width(240).default_height(700).content(&sidebar.root).build();
    window.present();
    settle();

    // Sin configurar no hay ni rastro.
    assert!(tip(&sidebar.root, "Assistant").is_none() && find(sidebar.root.upcast_ref(), &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == "Assistant")).is_none());
    sidebar.show(View::Assistant);
    assert_ne!(sidebar.view(), View::Assistant);

    let chat = Assistant::new(&["Selection", "Document"]);
    chat.set_notice("What you send goes to Example.");
    chat.set_hint("Ask");
    chat.set_suggestions(&["Fix Spelling", "Shorten"]);
    let acts = Rc::new(RefCell::new(vec![]));
    chat.connect_act({
        let acts = acts.clone();
        move |act| acts.borrow_mut().push(act)
    });
    sidebar.set_assistant(Some(chat.root.upcast_ref()));
    sidebar.show(View::Assistant);
    settle();
    assert_eq!(sidebar.view(), View::Assistant);
    // No el ancho de la ventana: cada versión de libadwaita le pone su mínimo.
    let narrowest = sidebar.root.measure(gtk::Orientation::Horizontal, -1).0;
    assert!(narrowest <= 240, "ensancha el panel: {narrowest}");
    assert!(read(&chat.root).contains("What you send goes to Example."));

    // Enviar.
    let view: gtk::TextView = find(chat.root.upcast_ref(), &|w| w.is::<gtk::TextView>()).and_downcast().unwrap();
    assert!(!tip(&chat.root, "Send").unwrap().is_sensitive());
    button(&chat.root, "Shorten").unwrap().emit_clicked();
    view.buffer().set_text("  \n ");
    assert!(!tip(&chat.root, "Send").unwrap().is_sensitive(), "se envía algo vacío");
    view.buffer().set_text(" Hello \n");
    chat.set_scope(1);
    tip(&chat.root, "Send").unwrap().emit_clicked();
    assert_eq!(acts.take(), [Act::Suggestion(1, 0), Act::Send("Hello".into(), 1)]);
    assert_eq!(view.buffer().char_count(), 0);

    // La respuesta llega por partes, y el botón es el de parar.
    chat.say("Hello");
    chat.start();
    tip(&chat.root, "Stop").unwrap().emit_clicked();
    assert_eq!(acts.take(), [Act::Stop]);
    chat.append("One **tw");
    chat.append("o** <b>three</b>");
    settle();
    assert!(read(&chat.root).contains("Hello|One two <b>three</b>"), "{}", read(&chat.root));
    assert!(!read(&chat.root).contains("What you send"));
    chat.finish();
    chat.append("late");
    settle();
    assert!(!read(&chat.root).contains("late"));
    assert!(tip(&chat.root, "Stop").is_none());

    // Un error sin nada escrito no deja hueco, y desaparece al repetir.
    chat.start();
    chat.fail("No connection", true);
    button(&chat.root, "Try Again").unwrap().emit_clicked();
    chat.start();
    assert!(!read(&chat.root).contains("No connection"));
    chat.append("Long answer\n\n".repeat(60).as_str());
    chat.finish();
    settle();
    let end = find(chat.root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::ScrolledWindow>()).and_downcast::<gtk::ScrolledWindow>().unwrap().vadjustment();
    assert!(end.upper() > end.page_size() && end.value() + end.page_size() >= end.upper() - 1.0, "no sigue lo que llega");
    assert_eq!(acts.take(), [Act::Retry]);

    // Los cambios propuestos.
    for id in ["a", "b"] {
        chat.propose(&Proposal { id: id.into(), title: format!("New text {id}"), text: "<Better> & shorter".into(), detail: "Page 1".into() });
    }
    settle();
    let at_end = || end.value() + end.page_size() >= end.upper() - 1.0;
    assert!(at_end(), "el cambio propuesto queda fuera de la vista");
    // Quien sube a leer se queda donde está.
    end.set_value(end.value() - 200.0);
    let there = end.value();
    chat.start();
    chat.append("More");
    chat.finish();
    settle();
    assert_eq!(end.value(), there);
    end.set_value(end.upper());
    tip(&chat.root, "Go to This Place").unwrap().emit_clicked();
    button(&chat.root, "Accept").unwrap().emit_clicked();
    chat.decide("a", Some(Decision::Accepted));
    settle();
    let discard = option(&chat.root, "Reject");
    discard.grab_focus();
    discard.emit_clicked();
    chat.decide("b", Some(Decision::Outdated));
    settle();
    let now = read(&chat.root);
    assert!(now.contains("<Better> & shorter") && now.contains("|Accepted|") && now.contains("|The document has changed|"), "{now}");
    assert!(gtk::prelude::GtkWindowExt::focus(&window).is_some_and(|w| w.is_ancestor(&chat.root)), "el foco se va del panel");
    assert_eq!(acts.take(), [Act::Go("a".into()), Act::Accept("a".into()), Act::Discard("b".into())]);
    // Al deshacer, vuelve a esperar respuesta.
    chat.decide("a", None);
    settle();
    assert!(read(&chat.root).contains("|Accept|") && !read(&chat.root).contains("Accepted"));

    // Otra conversación, también con una respuesta a medias.
    chat.start();
    chat.append("half");
    tip(&chat.root, "New Conversation").unwrap().emit_clicked();
    settle();
    assert!(read(&chat.root).contains("What you send") && !read(&chat.root).contains("half"));
    assert!(tip(&chat.root, "Send").is_some());
    assert_eq!(acts.take(), [Act::New]);

    // Al quitar el servicio, el panel vuelve a lo de siempre.
    sidebar.set_assistant(None);
    settle();
    assert_ne!(sidebar.view(), View::Assistant);
    assert!(!chat.root.is_mapped());

    // El campo suelto envía lo mismo que el de la conversación, y sin nada escrito no envía.
    let sent = Rc::new(RefCell::new(vec![]));
    let field = Composer::new({
        let sent = sent.clone();
        move |said| sent.borrow_mut().push(said)
    });
    field.set_hint("Ask");
    adw::prelude::AdwWindowExt::set_content(&window, Some(&field.root));
    settle();
    let send = tip(&field.root, "Send").unwrap();
    assert!(!send.is_sensitive() && read(&field.root).contains("Ask"));
    let view = find(field.root.upcast_ref(), &|w| w.is::<gtk::TextView>()).and_downcast::<gtk::TextView>().unwrap();
    view.buffer().set_text("  Shorter ");
    assert!(send.is_sensitive() && !read(&field.root).contains("Ask"));
    send.emit_clicked();
    assert_eq!(*sent.borrow(), ["Shorter"]);
    assert!(!send.is_sensitive());

    // Sin nada que elegir, la fila de arriba no está.
    let chat = Assistant::new(&[]);
    adw::prelude::AdwWindowExt::set_content(&window, Some(&chat.root));
    settle();
    assert!(tip(&chat.root, "New Conversation").is_none());
}
