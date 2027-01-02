mod common;

use adw::prelude::*;
use common::settle;
use gtk::gio;
use posy_ui::{SectionName, section::PADDING};

#[test]
fn a_section_name_keeps_to_the_edges_of_the_thumbnails() {
    adw::init().unwrap();
    const WIDTH: i32 = 150;
    let name = |text: &str| SectionName::new(text, &format!("Sección: {text}"), WIDTH, |_| gio::Menu::new());
    let (short, long) = (name("Uno"), name("Una sección con un nombre que no cabe en la miniatura"));
    let thumbnail = || gtk::Box::builder().width_request(WIDTH).height_request(80).halign(gtk::Align::Center).build();

    // Centradas en el panel, como en Leaf.
    let centred = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let page = thumbnail();
    centred.append(&short.root);
    centred.append(&page);
    centred.append(&long.root);
    // Detrás de un número, como en Petal.
    let numbered = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let other = name("Una sección con un nombre que no cabe en la miniatura");
    let (head, row) = (gtk::Box::new(gtk::Orientation::Horizontal, 0), gtk::Box::new(gtk::Orientation::Horizontal, PADDING));
    let (space, number, slide) = (gtk::Label::new(None), gtk::Label::new(Some("12")), thumbnail());
    let group = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    group.add_widget(&space);
    group.add_widget(&number);
    head.append(&space);
    head.append(&other.root);
    row.append(&number);
    row.append(&slide);
    numbered.append(&head);
    numbered.append(&row);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&centred);
    content.append(&numbered);
    let window = gtk::Window::builder().child(&content).default_width(260).default_height(400).build();
    window.present();
    settle();

    let edges = |w: &gtk::Widget| {
        let area = w.compute_bounds(&window).unwrap();
        (area.x(), area.x() + area.width())
    };
    let inside = |name: &SectionName| {
        let content = name.button.child().unwrap();
        (edges(&content.first_child().unwrap()).0, edges(&content.last_child().unwrap()).1)
    };
    let (left, right) = edges(page.upcast_ref());
    assert_eq!(inside(&short).0, left);
    assert!(inside(&short).1 < right, "la flecha va junto al nombre");
    assert_eq!(inside(&long), (left, right));
    assert_eq!(inside(&other), edges(slide.upcast_ref()));

    short.set_width(WIDTH - 20);
    settle();
    assert_eq!(inside(&short).0, left + 10.0);
}
