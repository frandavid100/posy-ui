//! TEMPORAL: lo que cuestan las miniaturas del historial. `GUARDAR=1` las prepara; `SIN=1` no las carga.
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use posy_ui::{Sidebar, start, thumbnails};
use std::time::Instant;
const APP: &str = "Posy-medir";
fn rss() -> u64 {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    text.lines().find(|l| l.starts_with("Pss:")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}
fn main() {
    adw::init().unwrap();
    let folder = std::env::temp_dir().join("posy-medir");
    let wait = |ms| glib::MainContext::default().block_on(glib::timeout_future(std::time::Duration::from_millis(ms)));
    if std::env::var_os("GUARDAR").is_some() {
        std::fs::create_dir_all(&folder).unwrap();
        for i in 0..10 {
            let path = folder.join(format!("{i}.docx"));
            std::fs::write(&path, "x").unwrap();
            let uri = gio::File::for_path(&path).uri();
            gtk::RecentManager::default().add_full(&uri, &gtk::RecentData::new(None, None, "text/plain", APP, "x %u", &[], false));
            // Una página vertical llena de texto, dibujada a 794 px de ancho.
            let snapshot = gtk::Snapshot::new();
            let label = gtk::Label::new(None);
            let layout = label.create_pango_layout(Some(&format!("{i} El huerto de la azotea necesita agua y sombra. ").repeat(60)));
            layout.set_width(600 * gtk::pango::SCALE);
            snapshot.append_color(&gdk::RGBA::WHITE, &gtk::graphene::Rect::new(0.0, 0.0, 794.0, 1123.0));
            snapshot.translate(&gtk::graphene::Point::new(90.0, 90.0));
            snapshot.append_layout(&layout, &gdk::RGBA::BLACK);
            let page = snapshot.to_paintable(Some(&gtk::graphene::Size::new(794.0, 1123.0))).unwrap();
            let start = Instant::now();
            thumbnails::keep(APP, &uri, Some(&page));
            println!("guardar {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
        wait(3000);
        return;
    }
    let sidebar = Sidebar::new("Hojas");
    let window = adw::Window::builder().default_width(900).default_height(1000).content(&sidebar.root).build();
    window.present();
    wait(1500);
    let before = rss();
    let start = Instant::now();
    if std::env::var_os("SIN").is_some() {
        sidebar.start.set(start::Kind::Recent, start::recent(APP));
    } else {
        sidebar.start.show_recent(APP);
    }
    let took = start.elapsed();
    sidebar.set_starting(true);
    wait(1500);
    println!("mostrar {:.1} ms; antes {before} kB, después {} kB", took.as_secs_f64() * 1000.0, rss());
}
