//! Si la interfaz puede moverse.
use gtk::{glib, prelude::*};

/// La propiedad de «Reducir movimiento». Es de GTK 4.22, así que se busca por su nombre.
const REDUCED: &str = "gtk-interface-reduced-motion";

/// ¿Hay que animar los movimientos propios de la app? No, si en el sistema están apagadas las animaciones
/// o se ha pedido menos movimiento. Se mira en cada movimiento: puede cambiar con la app abierta.
///
/// Sin animar, lo que se mueve tiene que aparecer directamente en su sitio. No es para el parpadeo del
/// cursor, que tiene su propia opción en el sistema.
pub fn animates(widget: &impl IsA<gtk::Widget>) -> bool {
    let settings = widget.as_ref().settings();
    settings.is_gtk_enable_animations() && !is_reduced(&settings)
}

fn is_reduced(settings: &gtk::Settings) -> bool {
    settings.find_property(REDUCED).is_some() && glib::EnumValue::from_value(&settings.property_value(REDUCED)).is_some_and(|(_, value)| value.nick() == "reduce")
}
