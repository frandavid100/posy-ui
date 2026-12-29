use std::cell::Cell;

const CSS: &str = "
popover.posy-menu > contents { padding: 6px; }
.posy-menu .posy-header { min-height: 34px; padding: 0 10px; }
.posy-menu .posy-header button { min-width: 24px; min-height: 24px; padding: 2px; margin-left: -6px; margin-right: 4px; }
.posy-menu .posy-header button:dir(rtl) { margin-left: 4px; margin-right: -6px; }
.posy-menu separator { margin: 4px 6px; }
.posy-menu .posy-row { min-height: 24px; padding: 6px 10px; border-radius: 6px; font-weight: normal; }
/* El nombre de un interruptor o de un control, con el mismo gris que el resto de filas. */
.posy-menu box.posy-row > label:disabled { opacity: 0.5; }
button.posy-swatch { padding: 4px; min-width: 20px; min-height: 20px; border-radius: 6px; }
.posy-palette { padding: 2px 4px 0; }
/* Las muestras empiezan donde las del selector de GTK. */
.posy-palette .posy-theme { margin: 0 -4px; }
.posy-palette .posy-row { padding: 6px 10px; min-height: 24px; font-weight: normal; border-radius: 6px; }
/* Sitio para la sombra de la lista, que la zona que se desplaza recorta. */
.posy-list { margin: 3px; }
.posy-bar { padding: 6px; }
.posy-bar separator { margin: 6px 3px; }
.posy-menu .posy-caption { padding: 6px 10px 2px; }
.posy-menu .posy-heading { padding: 6px 10px; }
";

/// Carga los estilos y los iconos la primera vez que se crea una pieza.
pub(crate) fn install() {
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    let Some(display) = gtk::gdk::Display::default() else { return };
    if DONE.replace(true) {
        return;
    }
    crate::icons::install();
    let css = gtk::CssProvider::new();
    css.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}
