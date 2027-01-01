//! Necesita una pantalla: `xvfb-run cargo test`.
use gtk::{glib, prelude::*};
use posy_ui::animates;

#[test]
fn motion() {
    adw::init().unwrap();
    let widget = gtk::Label::new(None);
    let settings = widget.settings();
    settings.set_gtk_enable_animations(true);
    assert!(animates(&widget));
    settings.set_gtk_enable_animations(false);
    assert!(!animates(&widget));
    settings.set_gtk_enable_animations(true);

    let name = "gtk-interface-reduced-motion";
    let Some(property) = settings.find_property(name) else {
        // Por debajo no existe, y no pasa nada.
        return assert!(gtk::minor_version() < 22);
    };
    let values = glib::EnumClass::with_type(property.value_type()).unwrap();
    for (nick, expected) in [("reduce", false), ("no-preference", true)] {
        settings.set_property_from_value(name, &values.to_value_by_nick(nick).unwrap());
        assert_eq!(animates(&widget), expected, "{nick}");
    }
}
