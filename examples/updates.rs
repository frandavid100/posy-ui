//! Una app mínima que se actualiza sola en Mac: una nota, y las preguntas de siempre al cerrar.
//! Se empaqueta con `.github/mac/package.py`.
use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use gtk::{gio, glib};
use posy_ui::{About, dialogs, dialogs::Changes, keys, updates::Updates};

const ID: &str = "io.github.frandavid100.posy.updates";
const VERSION: &str = match option_env!("DEMO_VERSION") {
    Some(version) => version,
    None => "0",
};

fn main() -> glib::ExitCode {
    println!("version {VERSION}");
    let app = adw::Application::builder().application_id(ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_startup(|app| {
        let updates = Updates::start();
        println!("actualizador {}", updates.is_some());
        build(app, updates);
    });
    app.connect_activate(|app| app.active_window().unwrap().present());
    app.connect_shutdown(|_| println!("cerrada"));
    // Sin argumentos: `--cambios` es de la prueba, no de GTK.
    app.run_with_args::<&str>(&[])
}

fn action(app: &adw::Application, name: &str, run: impl Fn() + 'static) {
    let action = gio::SimpleAction::new(name, None);
    let label = name.to_owned();
    action.connect_activate(move |_, _| {
        println!("orden {label}");
        run();
    });
    app.add_action(&action);
}

fn build(app: &adw::Application, updates: Option<Updates>) {
    let note = gtk::TextView::builder().top_margin(24).left_margin(24).right_margin(24).wrap_mode(gtk::WrapMode::Word).build();
    note.buffer().set_text(&format!("Esta es la versión {VERSION}."));
    let changed = Rc::new(Cell::new(std::env::args().any(|arg| arg == "--cambios")));
    note.buffer().connect_changed({
        let changed = changed.clone();
        move |_| changed.set(true)
    });
    if changed.get() {
        note.buffer().insert_at_cursor(" Una frase sin guardar.");
    }

    let menu = gio::Menu::new();
    menu.append(Some("Preferencias"), Some("app.preferences"));
    if updates.is_some() {
        menu.append(Some("Buscar actualizaciones…"), Some("app.update"));
    }
    menu.append(Some("Acerca de"), Some("app.about"));
    let header = adw::HeaderBar::new();
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).build());
    let view = adw::ToolbarView::builder().content(&note).build();
    view.add_top_bar(&header);
    let window = adw::ApplicationWindow::builder().application(app).title(format!("Nota: versión {VERSION}")).default_width(760).default_height(520).content(&view).build();

    window.connect_close_request({
        let changed = changed.clone();
        let asking = Rc::new(Cell::new(false));
        move |window| {
            if !changed.get() {
                return glib::Propagation::Proceed;
            }
            if !asking.replace(true) {
                let (window, changed, asking) = (window.clone(), changed.clone(), asking.clone());
                glib::spawn_future_local(async move {
                    let answer = dialogs::ask_save(&window, "Nota").await;
                    println!("respuesta {answer:?}");
                    asking.set(false);
                    if answer != Changes::Cancel {
                        changed.set(false);
                        window.close();
                    }
                });
            }
            glib::Propagation::Stop
        }
    });
    let shown = window.clone();
    action(app, "quit", move || shown.close());
    keys::set_accels(app, "app.quit", &["<Control>q"]);
    let shown = window.clone();
    action(app, "about", move || {
        let about = About { name: "Nota", id: ID, version: VERSION, developer: "David Prieto", comments: "Prueba de actualización", repository: None, news: &[] };
        about.show(&shown);
    });
    keys::set_accels(app, "app.preferences", &["<Control>comma"]);
    if let Some(updates) = &updates {
        let updates = updates.clone();
        action(app, "update", move || updates.check());
        keys::set_accels(app, "app.update", &["<Control>u"]);
    }
    let shown = window.clone();
    action(app, "preferences", move || {
        let dialog = adw::PreferencesDialog::new();
        let page = adw::PreferencesPage::new();
        let group = adw::PreferencesGroup::builder().title("Actualizaciones").build();
        if let Some(updates) = &updates {
            group.add(&updates.row());
        }
        page.add(&group);
        dialog.add(&page);
        dialog.present(Some(&shown));
    });
}
