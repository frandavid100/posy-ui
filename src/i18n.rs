//! Los pocos textos propios de la biblioteca. Los de cada menú los pone, ya traducidos, la app.

pub(crate) fn text(id: &'static str) -> &'static str {
    let spanish = gtk::glib::language_names().first().is_some_and(|name| name.starts_with("es"));
    match id {
        "Back" if spanish => "Atrás",
        "More Options" if spanish => "Más opciones",
        "Background" if spanish => "Fondo",
        "Text" if spanish => "Texto",
        "Accent" if spanish => "Énfasis",
        "Theme Colors" if spanish => "Colores del tema",
        "Undo" if spanish => "Deshacer",
        "Redo" if spanish => "Rehacer",
        "Undo (Ctrl+Z)" if spanish => "Deshacer (Ctrl+Z)",
        "Redo (Ctrl+Shift+Z)" if spanish => "Rehacer (Ctrl+Mayús+Z)",
        "Undo History" if spanish => "Historial de deshacer",
        "Redo History" if spanish => "Historial de rehacer",
        "Zoom Out" if spanish => "Reducir",
        "Zoom In" if spanish => "Ampliar",
        "Zoom Out (Ctrl+-)" if spanish => "Reducir (Ctrl+-)",
        "Zoom In (Ctrl++)" if spanish => "Ampliar (Ctrl++)",
        "Choose the Zoom" if spanish => "Elegir el zoom",
        "{action} ({count} steps)" if spanish => "{action} ({count} pasos)",
        _ => id,
    }
}
