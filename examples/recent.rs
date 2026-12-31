//! Para probar los recientes, también dentro de un Flatpak. Escribe los que hay y si se pueden leer.
//! Apunta los archivos que recibe y, con `ELEGIR`, el que se elija en el diálogo de abrir. Con `FIJAR`
//! pide además al portal de documentos que los conserve.
use adw::prelude::*;
use gtk::{gio, glib};
use posy_ui::start;

const NAME: &str = "Prueba";

fn main() -> glib::ExitCode {
    let app =
        adw::Application::builder().application_id("io.github.frandavid100.posy.recent").flags(gio::ApplicationFlags::NON_UNIQUE | gio::ApplicationFlags::HANDLES_OPEN).build();
    app.connect_activate(|app| build(app, &[]));
    app.connect_open(|app, files, _| build(app, files));
    app.run()
}

fn build(app: &adw::Application, files: &[gio::File]) {
    let window = adw::ApplicationWindow::builder().application(app).title("Recientes").default_width(400).default_height(300).build();
    window.present();
    let files = files.to_vec();
    glib::spawn_future_local(async move {
        glib::timeout_future_seconds(1).await;
        for card in start::recent(NAME) {
            let read = gio::File::for_uri(&card.id).path().map(std::fs::read_to_string);
            println!("reciente {} | {} | {:?} | {read:?}", card.id, card.name, card.detail);
        }
        for file in files {
            remember(&file);
        }
        if std::env::var_os("ELEGIR").is_some() {
            match gtk::FileDialog::new().open_future(Some(&window)).await {
                Ok(file) => remember(&file),
                Err(e) => println!("error {e}"),
            }
        }
        glib::timeout_future_seconds(2).await;
        window.close();
    });
}

fn remember(file: &gio::File) {
    println!("apuntado {}", file.uri());
    if std::env::var_os("FIJAR").is_some() {
        println!("fijado {:?}", keep(file));
    }
    let data = gtk::RecentData::new(None, None, "text/plain", NAME, "recent %u", &[], false);
    gtk::RecentManager::default().add_full(&file.uri(), &data);
}

/// Lo añade otra vez al portal, ahora para siempre.
fn keep(file: &gio::File) -> Result<String, String> {
    let error = |e: &dyn std::fmt::Display| e.to_string();
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| error(&e))?;
    let list = gio::UnixFDList::new();
    let open = std::fs::File::open(file.path().ok_or("sin ruta")?).map_err(|e| error(&e))?;
    let index = list.append(&open).map_err(|e| error(&e))?;
    let arguments = glib::Variant::tuple_from_iter([glib::variant::Handle(index).to_variant(), true.to_variant(), true.to_variant()]);
    let (answer, _) = bus
        .call_with_unix_fd_list_sync(
            Some("org.freedesktop.portal.Documents"),
            "/org/freedesktop/portal/documents",
            "org.freedesktop.portal.Documents",
            "Add",
            Some(&arguments),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            Some(&list),
            gio::Cancellable::NONE,
        )
        .map_err(|e| error(&e))?;
    Ok(answer.print(false).into())
}
