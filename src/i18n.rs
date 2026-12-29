//! Los pocos textos propios de la biblioteca. Los de cada menú los pone, ya traducidos, la app.

pub(crate) fn text(id: &'static str) -> &'static str {
    let spanish = gtk::glib::language_names().first().is_some_and(|name| name.starts_with("es"));
    match id {
        "Back" if spanish => "Atrás",
        "More Options" if spanish => "Más opciones",
        "Other Color…" if spanish => "Otro color…",
        "Background" if spanish => "Fondo",
        "Text" if spanish => "Texto",
        "Accent" if spanish => "Énfasis",
        "Theme Colors" if spanish => "Colores del tema",
        "GNOME Colors" if spanish => "Colores de GNOME",
        "Blue" if spanish => "Azul",
        "Green" if spanish => "Verde",
        "Yellow" if spanish => "Amarillo",
        "Orange" if spanish => "Naranja",
        "Red" if spanish => "Rojo",
        "Purple" if spanish => "Morado",
        "Brown" if spanish => "Marrón",
        "Light" if spanish => "Claro",
        "Dark" if spanish => "Oscuro",
        _ => id,
    }
}
