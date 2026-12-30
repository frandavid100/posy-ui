//! Para probar los atajos en cada sistema: una zona que escribe lo que le llega, y un campo de GTK.
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use posy_ui::{History, Zoom, keys, shortcuts};

/// Los de Stem y Petal.
const ACTIONS: [(&str, &str); 14] = [
    ("new", "<Control>n"),
    ("save", "<Control>s"),
    ("save-as", "<Control><Shift>s"),
    ("close-it", "<Control>w"),
    ("find", "<Control>f"),
    ("replace", "<Control>h"),
    ("undo", "<Control>z"),
    ("redo", "<Control><Shift>z"),
    ("slide-new", "<Control>m"),
    ("zoom-in", "<Control>plus"),
    ("zoom-reset", "<Control>0"),
    ("fullscreen", "F11"),
    ("shortcuts", "<Control>question"),
    ("present", "F5"),
];

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.frandavid100.posy.keys").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &adw::Application) {
    let window = adw::ApplicationWindow::builder().application(app).title("Teclas").default_width(900).default_height(640).build();
    let rows: Vec<_> = ACTIONS.iter().map(|(name, keys)| (name.to_string(), *keys)).collect();
    for (name, accelerators) in ACTIONS {
        let action = gio::SimpleAction::new(name, None);
        let (weak, rows) = (window.downgrade(), rows.clone());
        action.connect_activate(move |action, _| {
            println!("orden {}", action.name());
            if let Some(window) = weak.upgrade().filter(|_| action.name() == "shortcuts") {
                shortcuts::show(&window, &[("Archivo", rows.clone())]);
            }
        });
        window.add_action(&action);
        keys::set_accels(app, &format!("win.{name}"), &[accelerators]);
    }
    window.add_action(&gio::SimpleAction::new_stateful("zoom", Some(glib::VariantTy::UINT32), &100u32.to_variant()));

    let zone = gtk::DrawingArea::builder().focusable(true).vexpand(true).content_height(200).build();
    let pressed = gtk::EventControllerKey::new();
    pressed.connect_key_pressed(|_, key, _, raw| {
        let state = keys::state(key, raw);
        let (text, held) = keys::text(key, raw);
        println!("tecla {:?} {raw:?} -> {state:?}, texto {:?} {held:?}, escribe {}", key.name(), text.name(), keys::writes(raw));
        glib::Propagation::Proceed
    });
    zone.add_controller(pressed);
    let click = gtk::GestureClick::builder().button(0).build();
    click.connect_pressed(glib::clone!(
        #[weak]
        zone,
        move |click, _, _, _| {
            zone.grab_focus();
            println!("clic {} orden {}", click.current_button(), click.current_event_state().contains(keys::COMMAND));
        }
    ));
    zone.add_controller(click);
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    wheel.connect_scroll(|wheel, _, _| {
        println!("rueda orden {}", wheel.current_event_state().contains(keys::COMMAND));
        glib::Propagation::Stop
    });
    zone.add_controller(wheel);

    let entry = gtk::Entry::builder().text("uno dos tres").build();
    entry.connect_changed(|entry| println!("campo {:?}", entry.text()));
    entry.connect_has_focus_notify(|entry| println!("foco del campo {}", entry.has_focus()));
    let page = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(12).margin_start(12).margin_end(12).build();
    page.append(&entry);
    page.append(&zone);

    let tabs = adw::TabView::new();
    keys::free_digits(&tabs);
    tabs.append(&page).set_title("Una");
    tabs.append(&gtk::Label::new(Some("Otra"))).set_title("Otra");
    tabs.connect_selected_page_notify(|tabs| println!("pestaña {:?}", tabs.selected_page().map(|page| page.title())));
    let header = adw::HeaderBar::new();
    let history = History::new("win.undo", "win.redo", |_| vec![Some("Escribir".into()), Some("Negrita".into())], |_, _| {});
    header.pack_start(&history.root);
    let zoom = Zoom::new("win.zoom-out", "win.zoom-in", &[], |percent| format!("win.zoom(uint32 {percent})"));
    header.pack_end(&zoom.root);
    let view = adw::ToolbarView::builder().content(&tabs).build();
    view.add_top_bar(&header);
    window.set_content(Some(&view));
    let kept = (history, zoom);
    window.connect_destroy(move |_| {
        let _ = &kept;
    });
    window.present();
    if std::env::var_os("CAMPO").is_some() {
        entry.grab_focus()
    } else {
        zone.grab_focus()
    };
    // Lo mismo que se ve al abrir cada cosa, para las capturas.
    let which = std::env::var("ABRE").unwrap_or_default();
    glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || match which.as_str() {
        "atajos" => {
            let _ = WidgetExt::activate_action(&window, "win.shortcuts", None);
        }
        "zoom" => find(window.upcast_ref(), "zoom").popup(),
        "deshacer" => find(window.upcast_ref(), "deshacer").popup(),
        _ => {}
    });
}

/// El botón del zoom o el de la lista de deshacer.
fn find(window: &gtk::Widget, which: &str) -> gtk::MenuButton {
    fn all(widget: &gtk::Widget, found: &mut Vec<gtk::MenuButton>) {
        if let Some(button) = widget.downcast_ref::<gtk::MenuButton>() {
            found.push(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            all(&widget, found);
            child = widget.next_sibling();
        }
    }
    let mut found = vec![];
    all(window, &mut found);
    found.swap_remove(if which == "zoom" { found.len() - 1 } else { 0 })
}
