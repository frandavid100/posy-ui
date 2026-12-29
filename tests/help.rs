mod common;

use adw::prelude::*;
use common::{find, settle};
use posy_ui::{About, shortcuts};

#[test]
fn help() {
    adw::init().unwrap();
    let window = adw::Window::builder().default_width(800).default_height(600).content(&gtk::Label::new(None)).build();
    window.present();
    settle();

    let mut about = About {
        name: "Prueba",
        id: "io.github.frandavid100.posy.demo",
        version: "1.2",
        developer: "Ana",
        comments: "Una prueba",
        repository: Some("https://example.org/prueba"),
        news: &["Suma & sigue"],
    };
    let dialog = about.dialog();
    assert_eq!(dialog.issue_url(), "https://example.org/prueba/issues");
    assert_eq!(dialog.release_notes(), "<ul><li>Suma &amp; sigue</li></ul>");
    assert!(dialog.debug_info().starts_with("Prueba: 1.2\n"));
    assert_eq!(dialog.debug_info_filename(), "prueba-debug-info.txt");
    (about.repository, about.news) = (None, &[]);
    assert_eq!(about.dialog().issue_url(), "");
    about.show(&window);
    settle();
    let shown = window.visible_dialog().unwrap();
    assert!(shown.is::<adw::AboutDialog>());
    shown.force_close();
    settle();

    // Con textos prestados y con textos propios, como los usan Petal y Stem.
    shortcuts::show(&window, &[("Archivo", [("Abrir…", "<Control>o"), ("Cortar & pegar", "<Control>x <Control>v")])]);
    settle();
    let has = |text: &str| {
        let label = |w: &gtk::Widget| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text);
        let windows = gtk::Window::list_toplevels();
        windows.iter().any(|w| w.is_visible() && find(w, &label).is_some())
    };
    assert!(has("Abrir"), "sin puntos suspensivos");
    assert!(has("Cortar & pegar"));
    gtk::Window::list_toplevels().into_iter().filter(|w| w != window.upcast_ref::<gtk::Widget>()).for_each(|w| w.downcast::<gtk::Window>().unwrap().destroy());
    shortcuts::show(&window, &[("Celdas".to_string(), vec![("Editar".to_string(), "F2")])]);
    settle();
    assert!(has("Editar"));
}
