use std::cell::Cell;

use gtk::prelude::*;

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
/* Sitio para la sombra del marco. */
.posy-list { margin: 3px; }
/* El fondo es el del marco; con los dos, en oscuro saldría más claro. */
.posy-list > viewport > list { background: none; }
.posy-list > viewport > list > row:not(:last-child) { border-bottom: 1px solid @card_shade_color; }
.posy-drop-before { box-shadow: inset 0 2px @accent_color; }
.posy-drop-after { box-shadow: inset 0 -2px @accent_color; }
.posy-bar { padding: 6px; }
.posy-bar separator { margin: 6px 3px; }
.posy-menu .posy-caption { padding: 6px 10px 2px; }
.posy-menu .posy-heading { padding: 6px 10px; }
.posy-tabs, .posy-add, .posy-choices { padding: 6px; }
.posy-add + .posy-tabs { padding-top: 0; }
.posy-tabs button { border-radius: 10px; }
.posy-choice > button:not(:hover) { background: transparent; box-shadow: none; }
.posy-start { padding: 6px 0; }
.posy-section { padding: 10px 16px 4px; }
.posy-section:first-child { padding-top: 4px; }
.posy-card { padding: 8px 12px; margin: 2px 0; font-weight: normal; }
.posy-card .posy-detail { font-size: smaller; }
.posy-thumbnail { border-radius: 6px; background: white; box-shadow: 0 0 0 1px alpha(black, 0.12); }
/* La miniatura es blanca también con el tema oscuro. */
.posy-lock { color: alpha(black, 0.55); }
/* Encima de una miniatura de cualquier color. */
button.posy-discard { margin: 16px 18px; background: @window_bg_color; color: @window_fg_color; min-width: 28px; min-height: 28px; padding: 0; box-shadow: 0 0 0 1px alpha(black, 0.12); }
button.posy-discard:hover { background: mix(@window_bg_color, @window_fg_color, 0.1); }
.posy-outline { padding-top: 0; }
.posy-outline > row { padding: 0 6px; min-height: 34px; }
button.posy-expander { min-width: 18px; min-height: 24px; padding: 0; }
.posy-cards { padding: 2px 6px 8px; }
.posy-finding { background: alpha(@window_fg_color, 0.08); border-radius: 12px; padding: 6px; }
.posy-finding.resolved .posy-go { opacity: 0.6; }
.posy-finding.deciding { padding: 6px 0 0; }
.posy-finding.deciding > :not(.posy-options) { margin: 0 6px 2px; }
.posy-go { padding: 4px; font-weight: normal; border-radius: 6px; }
.posy-all { padding: 0 6px 8px; }
.posy-compared { padding: 2px 10px 6px; }
.posy-empty { padding: 24px 12px; }
.posy-fields { padding: 6px 6px 0; }
.posy-fields entry { padding-right: 38px; }
.posy-fields entry:dir(rtl) { padding-right: 9px; padding-left: 38px; }
.posy-fields box > entry { padding-right: 9px; }
.posy-fields box > entry:dir(rtl) { padding-left: 9px; }
.posy-search-options { margin: 0 3px; }
.posy-search-options > button { background: transparent; box-shadow: none; min-width: 24px; min-height: 24px; padding: 2px; }
.posy-checks { padding: 8px; }
.posy-chat { padding: 3px 10px 10px; }
.posy-said { background: @accent_bg_color; color: @accent_fg_color; border-radius: 12px; padding: 7px 10px; margin-left: 28px; }
.posy-said selection { background: alpha(@accent_fg_color, 0.3); color: @accent_fg_color; }
.posy-answer { background: alpha(@window_fg_color, 0.08); border-radius: 12px; padding: 7px 10px; }
.posy-said:focus-visible, .posy-answer:focus-visible { outline: 2px solid alpha(@accent_color, 0.5); outline-offset: 1px; }
.posy-said:dir(rtl) { margin-left: 0; margin-right: 28px; }
.posy-chat .posy-finding { background: alpha(@window_fg_color, 0.08); border-radius: 12px; }
.posy-proposal { background: alpha(@window_fg_color, 0.08); border-radius: 12px; }
.posy-proposal .posy-go { border-radius: 12px 12px 0 0; padding: 9px 10px; }
.posy-proposal .posy-decided { padding: 0 10px 9px; }
.posy-options button { border-radius: 0; border-top: 1px solid alpha(@window_fg_color, 0.12); padding: 8px 10px; min-height: 20px; }
.posy-options button:last-child { border-radius: 0 0 12px 12px; }
.posy-options button.suggested { color: @accent_color; }
.posy-proposal > .posy-go:only-child { border-radius: 12px; }
.posy-proposal.selected { background: alpha(@window_fg_color, 0.14); }
.posy-proposal.resolved .posy-go { opacity: 0.6; }
.posy-begin > button { padding-left: 6px; padding-right: 6px; }
.posy-line { padding: 0 6px 4px; }
.posy-place { padding: 2px 6px; font-weight: normal; min-width: 0; }
.posy-decided { padding: 4px; }
.posy-code { background: alpha(@window_fg_color, 0.07); border-radius: 6px; padding: 6px 8px; }
.posy-cell { padding: 4px 6px 4px 0; }
.posy-cell:dir(rtl) { padding: 4px 0 4px 6px; }
.posy-rule { border-top: 1px solid alpha(@window_fg_color, 0.15); }
.posy-write { padding: 6px; }
.posy-write .posy-field { background: alpha(@window_fg_color, 0.07); border-radius: 10px; }
.posy-write .posy-field:focus-within { outline: 2px solid alpha(@accent_color, 0.5); outline-offset: -2px; }
.posy-write textview, .posy-write textview > text { background: transparent; }
.posy-write button { min-width: 28px; min-height: 28px; padding: 0; margin: 4px; }
.posy-ideas { padding: 0 10px 10px; }
.posy-group { padding: 8px 14px 2px; }
.posy-section-name { margin: 8px 0 4px; }
.posy-section-name > button { padding: 2px 8px; min-height: 24px; }
button.posy-replace { min-width: 24px; min-height: 24px; padding: 0; }
.posy-fields button.posy-replace { min-width: 32px; min-height: 32px; }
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

/// Una fila con un nombre cualquiera, que puede llevar `&` o `<`. Los textos van después de crearla:
/// si no, libadwaita los lee una vez como si fueran marcas.
pub(crate) fn plain_row(title: &str, subtitle: &str) -> adw::ActionRow {
    use adw::prelude::*;
    let row = adw::ActionRow::builder().use_markup(false).title_lines(2).subtitle_lines(2).build();
    row.set_title(title);
    row.set_subtitle(subtitle);
    row
}

/// Un aviso breve en el sitio de una lista vacía.
pub(crate) fn empty(title: &str, hint: &str) -> gtk::Box {
    let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["posy-empty"]).build();
    for class in ["heading", "dim-label"] {
        root.append(&gtk::Label::builder().wrap(true).justify(gtk::Justification::Center).max_width_chars(1).hexpand(true).css_classes([class]).build());
    }
    set_empty(&root, title, hint);
    root
}

pub(crate) fn set_empty(root: &gtk::Box, title: &str, hint: &str) {
    for (label, value) in [root.first_child(), root.last_child()].into_iter().zip([title, hint]) {
        if let Some(label) = label.and_downcast::<gtk::Label>() {
            label.set_label(value);
            label.set_visible(!value.is_empty());
        }
    }
}

/// El texto de un botón tan ancho como el panel. Si no cabe, ocupa otra línea en vez de cortarse.
pub(crate) fn button_label(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).justify(gtk::Justification::Center).build()
}
