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
        "Zoom Out" if spanish => "Disminuir zoom",
        "Zoom In" if spanish => "Aumentar zoom",
        "Choose the Zoom" if spanish => "Elegir el zoom",
        "Cancel" if spanish => "Cancelar",
        "Close" if spanish => "Cerrar",
        "Discard" if spanish => "Descartar",
        "Discard All" if spanish => "Descartar todo",
        "Save" if spanish => "Guardar",
        "Save Anyway" if spanish => "Guardar de todos modos",
        "Save a Copy…" if spanish => "Guardar una copia…",
        "Save Elsewhere…" if spanish => "Guardar en otro sitio…",
        "Save Changes?" if spanish => "¿Guardar los cambios?",
        "Save Changes to “{name}”?" if spanish => "¿Guardar los cambios de «{name}»?",
        "If you continue without saving, your changes will be lost." if spanish => "Si continúas sin guardar, se perderán los cambios.",
        "Select the files to save. Changes in unchecked files will be discarded." if spanish => {
            "Selecciona los archivos que quieres guardar. Se descartarán los cambios de los no marcados."
        }
        "Not saved to a file" if spanish => "Sin guardar en un archivo",
        "“{name}” Was Not Saved" if spanish => "«{name}» no se ha guardado",
        "Could Not Open “{name}”" if spanish => "No se ha podido abrir «{name}»",
        "Some Content Could Be Lost" if spanish => "Podría perderse parte del contenido",
        "Some Content Would Be Lost" if spanish => "Se perdería parte del contenido",
        "Save a copy to keep the original as it is." if spanish => "Guarda una copia para conservar el original tal como está.",
        "{action} ({count} steps)" if spanish => "{action} ({count} pasos)",
        "Start" if spanish => "Inicio",
        "Navigation" if spanish => "Navegación",
        "Structure" if spanish => "Estructura",
        "Review" if spanish => "Revisión",
        "Search" if spanish => "Buscar",
        "All" if spanish => "Todo",
        "Open Templates Folder" if spanish => "Abrir carpeta de plantillas",
        "Discard recovery of “{name}”" if spanish => "Descartar la recuperación de «{name}»",
        "Discard Recovery?" if spanish => "¿Descartar la recuperación?",
        "The recovery copy of “{name}” will be permanently deleted. This cannot be undone." if spanish => {
            "La copia de recuperación de «{name}» se eliminará para siempre. No se puede deshacer."
        }
        "Filter Navigation" if spanish => "Filtrar la navegación",
        "Nothing to Show" if spanish => "Nada que mostrar",
        "The document has no elements of this type." if spanish => "El documento no tiene elementos de este tipo.",
        "Expand “{name}”" if spanish => "Desplegar «{name}»",
        "Collapse “{name}”" if spanish => "Plegar «{name}»",
        "Review Filter" if spanish => "Filtro de revisión",
        "Nothing to Review" if spanish => "Nada que revisar",
        "Go to This Place" if spanish => "Ir a este sitio",
        "Reply" if spanish => "Responder",
        "Resolved" if spanish => "Resuelto",
        "Compare with an Earlier Version…" if spanish => "Comparar con otra versión…",
        "End Comparison" if spanish => "Terminar la comparación",
        "Compared with “{name}”" if spanish => "Comparado con «{name}»",
        _ => id,
    }
}

/// Cambia cada `{nombre}` por su valor. Un valor no se vuelve a mirar: puede llevar llaves.
pub(crate) fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let found = after.split_once('}').and_then(|(name, after)| Some((values.iter().find(|(n, _)| *n == name)?.1, after)));
        match found {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}
