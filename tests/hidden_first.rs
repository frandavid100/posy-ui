//! La herramienta que deja sitio a las demás. Necesita una pantalla: `xvfb-run cargo test`.
use adw::prelude::*;
use common::settle;
use posy_ui::{Group, Tool, Toolbar};

mod common;

#[test]
fn hidden_first() {
    adw::init().unwrap();
    let wide = |label: &str| gtk::Button::builder().label(label).width_request(150).build();
    let (a, b, c) = (wide("A"), wide("B"), wide("C"));
    let bar = Toolbar::new(
        vec![Group::new("Uno", vec![Tool::new("a", "", "A", &a), Tool::new("b", "", "B", &b).hidden_first()]), Group::new("Dos", vec![Tool::new("c", "", "C", &c)])],
        None,
    );
    let window = gtk::Window::builder().default_width(400).child(&bar.root).build();
    window.present();
    settle();
    assert!(a.is_mapped() && !b.is_mapped() && c.is_mapped(), "B deja su sitio a C, que va detrás");
    window.set_default_size(700, -1);
    settle();
    assert!(a.is_mapped() && b.is_mapped() && c.is_mapped(), "con sitio, vuelven todas");
    assert_eq!(b.prev_sibling().as_ref(), Some(a.upcast_ref()), "en el mismo orden");
}
