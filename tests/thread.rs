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

/// A cada mensaje, que es donde está su menú, se llega con el teclado, y de ninguno se pierde el foco.
fn keyboard(thread: &Thread, window: &adw::Window, content: &Content, acts: &RefCell<Vec<Act>>) {
    use gtk::DirectionType::{Down, TabBackward, TabForward, Up};
    let at = || gtk::prelude::GtkWindowExt::focus(window).map(|w| w.widget_name().to_string()).unwrap_or_default();
    let go = |way, to: &str| {
        window.child_focus(way);
        assert_eq!(at(), to, "{way:?}");
    };
    thread.focus();
    settle();
    let field = at();
    go(TabBackward, "2");
    go(TabBackward, "1");
    window.child_focus(TabBackward);
    assert!(
        gtk::prelude::GtkWindowExt::focus(window).unwrap().is::<gtk::ToggleButton>() || thread.root.first_child().unwrap().focus_child().is_some(),
        "no se sale hacia la cabecera"
    );
    go(TabForward, "1");
    go(TabForward, "2");
    go(Up, "1");
    go(Down, "2");
    go(TabForward, &field);

    // Con muchos, el que tiene el foco se ve, y se queda en su sitio aunque cambien las fechas.
    let many = |when: &str, count: usize| {
        let one =
            |i: usize| Message { id: format!("m{i}"), author: "Ana".into(), when: when.into(), text: "Text".into(), more: vec![("edit", "Edit".into())], ..Default::default() };
        Content { messages: (0..count).map(one).collect(), ..content.clone() }
    };
    thread.set(many("now", 14));
    settle();
    let talk = find(thread.root.upcast_ref(), &|w| w.has_css_class("posy-chat")).unwrap();
    let scroll = talk.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
    let whole = || {
        let it = gtk::prelude::GtkWindowExt::focus(window).unwrap().compute_bounds(&scroll).unwrap();
        it.y() >= 0.0 && it.y() + it.height() <= scroll.height() as f32
    };
    go(TabBackward, "m13");
    for i in (7..13).rev() {
        go(Up, &format!("m{i}"));
    }
    settle();
    assert!(whole(), "no se ve el mensaje con el foco");
    let before = scroll.vadjustment().value();
    thread.set(many("1 min", 14));
    settle();
    assert_eq!((at().as_str(), scroll.vadjustment().value()), ("m7", before));

    // El menú, con el teclado: al cerrarlo se vuelve al mensaje.
    let popover = || find(thread.root.upcast_ref(), &|w| w.is::<gtk::PopoverMenu>() && w.is_mapped() && w.parent().as_ref() == Some(thread.root.upcast_ref()));
    let open = || {
        let keys = gtk::prelude::GtkWindowExt::focus(window).unwrap().observe_controllers();
        let keys = (0..keys.n_items()).find_map(|i| keys.item(i).and_downcast::<gtk::EventControllerKey>()).unwrap();
        keys.emit_by_name::<bool>("key-pressed", &[&glib::translate::IntoGlib::into_glib(gtk::gdk::Key::Menu), &0u32, &gtk::gdk::ModifierType::empty()]);
        settle();
        popover().expect("no se abre el menú").downcast::<gtk::PopoverMenu>().unwrap()
    };
    open().popdown();
    settle();
    assert!(popover().is_none() && at() == "m7");
    let entry = find(open().upcast_ref(), &|w| w.type_().name() == "GtkModelButton").unwrap();
    entry.activate();
    settle();
    assert_eq!((acts.take(), at().as_str()), (vec![Act::DoTo("m7".into(), "edit")], "m7"));

    // Con el ratón, el foco sigue en lo que se escribe.
    thread.focus();
    let message = find(&talk, &|w| w.widget_name() == "m7").unwrap().observe_controllers();
    let click = (0..message.n_items()).find_map(|i| message.item(i).and_downcast::<gtk::GestureClick>()).unwrap();
    click.emit_by_name::<()>("pressed", &[&1i32, &5.0f64, &5.0f64]);
    settle();
    popover().expect("no se abre con el ratón").downcast::<gtk::PopoverMenu>().unwrap().popdown();
    settle();
    assert_eq!(at(), field);
    go(TabBackward, "m13");

    // Si el mensaje se borra, al campo; y sin campo, a volver.
    thread.set(many("now", 7));
    assert_eq!(at(), field);
    go(TabBackward, "m6");
    thread.set(Content { hint: None, ..many("now", 3) });
    assert!(tip(&thread.root, "Back").unwrap().has_focus());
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
    // Los botones de la ventana, como en GNOME y como en Mac.
    let settings = gtk::Settings::default().unwrap();
    for layout in ["close,minimize,maximize:", ":close"] {
        settings.set_gtk_decoration_layout(Some(layout));
        settle();
        let narrowest = thread.root.measure(gtk::Orientation::Horizontal, -1).0;
        assert!(narrowest <= 240, "ensancha el panel: {narrowest}, {layout}");
    }
    // El autor de lo propio sobra: está a la derecha y en color.
    assert!(sees(&thread.root, "Author 1") && !sees(&thread.root, "Author 2") && sees(&thread.root, "<b>Text</b> 2"));

    keyboard(&thread, &window, &content, &acts);
    thread.set(content.clone());

    // Al pasar a otra línea, el campo crece y la primera sigue entera.
    thread.focus();
    let view = find(thread.root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::TextView>()).and_downcast::<gtk::TextView>().unwrap();
    let line = view.height();
    for letter in "Can you sum up the whole document for me, please?".chars() {
        view.buffer().insert_at_cursor(&letter.to_string());
        view.scroll_mark_onscreen(&view.buffer().get_insert());
        let shown = view.vadjustment().unwrap();
        glib::MainContext::default().iteration(true);
        glib::MainContext::default().iteration(false);
        assert!(view.height() == line || shown.value() == 0.0, "primera línea cortada: {}", shown.value());
    }
    settle();
    let shown = view.vadjustment().unwrap();
    assert!(view.height() > line && shown.value() == 0.0, "{line} {} {} {} {}", view.height(), shown.value(), shown.page_size(), shown.upper());
    // Lo que ya no cabe sí se desplaza, hasta lo último.
    view.buffer().set_text(&"A line\n".repeat(20));
    view.scroll_mark_onscreen(&view.buffer().get_insert());
    settle();
    assert!(shown.value() > 0.0, "no se ve lo que se escribe");
    thread.write("");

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
