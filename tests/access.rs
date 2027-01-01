//! Necesita una pantalla: `xvfb-run cargo test`.
mod common;

use adw::prelude::*;
use common::settle;
use gtk::{AccessibleProperty, AccessibleRelation};
use posy_ui::{Tool, access};

#[test]
fn access() {
    adw::init().unwrap();

    // Cada parte del botón doble se lee con su nombre.
    let split = adw::SplitButton::builder().icon_name("edit-undo-symbolic").build();
    let body = split.first_child().unwrap();
    assert!(gtk::test_accessible_has_relation(&body, AccessibleRelation::LabelledBy), "si libadwaita lo arregla, sobra `name_split`");
    access::name_split(&split, "Deshacer", "Historial");
    assert!(!gtk::test_accessible_has_relation(&body, AccessibleRelation::LabelledBy));

    // Las filas con un número no se le esconden al lector.
    let role = || adw::SpinRow::with_range(0.0, 9.0, 1.0).accessible_role();
    assert_ne!(role(), gtk::AccessibleRole::ListItem, "si libadwaita lo arregla, sobra `show_spin_rows`");
    access::show_spin_rows();
    assert_eq!(role(), gtk::AccessibleRole::ListItem);

    // F6 pasa por las zonas que se pueden usar, en los dos sentidos.
    let zone = || {
        let zone = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zone.append(&gtk::Button::with_label("Uno"));
        zone.append(&gtk::Button::with_label("Dos"));
        zone.upcast::<gtk::Widget>()
    };
    let (page, hidden, empty, bar) = (gtk::DrawingArea::builder().focusable(true).build().upcast::<gtk::Widget>(), zone(), gtk::Label::new(None).upcast::<gtk::Widget>(), zone());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let zones = vec![page.clone(), hidden.clone(), empty.clone(), bar.clone()];
    zones.iter().for_each(|zone| content.append(zone));
    hidden.set_visible(false);
    let window = gtk::Window::builder().child(&content).default_width(300).default_height(200).build();
    window.present();
    settle();
    page.grab_focus();
    let focus = || gtk::prelude::GtkWindowExt::focus(&window).unwrap();
    access::next_zone(&window, &zones, false);
    assert!(focus().is_ancestor(&bar), "se salta la oculta y la que no tiene nada que enfocar");
    access::next_zone(&window, &zones, false);
    assert_eq!(focus(), page, "da la vuelta");
    access::next_zone(&window, &zones, true);
    assert!(focus().is_ancestor(&bar));
    hidden.set_visible(true);
    settle();
    access::next_zone(&window, &zones, true);
    assert!(focus().is_ancestor(&hidden));
    access::next_zone(&window, &[], false);

    // Sin lector de pantalla no cierra la app.
    access::announce(&page, "C4");

    // Una lista es una sola parada de Tab, donde GTK sabe hacerlo.
    let list = gtk::ListBox::new();
    access::one_stop(&list);
    assert_eq!(list.find_property("tab-behavior").is_some(), gtk::minor_version() >= 18);

    // El valor que enseña una herramienta se dice, y un botón con solo su nombre no lo repite.
    let tool = |label: &str, name: &str| {
        let button = gtk::MenuButton::builder().label(label).popover(&gtk::Popover::new()).build();
        Tool::new("format", "", name, &button);
        gtk::test_accessible_has_relation(&button.first_child().unwrap(), AccessibleRelation::DescribedBy)
    };
    assert!(tool("Moneda", "Formato de número"));
    assert!(!tool("Diapositiva", "Diapositiva"));

    // El nombre de un lienzo llega aunque cambie varias veces seguidas, y nunca se queda vacío.
    let name = access::SpokenName::default();
    for cell in ["A1, 2.100 €", "A2, 2.100 €", "A3, 2.100 €"] {
        name.set(&page, cell);
    }
    std::thread::sleep(std::time::Duration::from_millis(80));
    settle();
    assert_eq!(name.get(), "A3, 2.100 €");
    assert!(gtk::test_accessible_has_property(&page, AccessibleProperty::Label));
}
