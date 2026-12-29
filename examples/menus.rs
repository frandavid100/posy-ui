//! Los menús de elemento con el contenido que tienen hoy en Stem y Petal, sin sus documentos.
//! `cargo run --example menus`
use adw::prelude::*;
use gtk::{gio, glib};
use posy_ui::ElementMenu;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.frandavid100.posy.demo").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &adw::Application) {
    gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap()).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/icons"));
    let height = std::env::var("ALTO").ok().and_then(|v| v.parse().ok()).unwrap_or(620);
    let window = adw::ApplicationWindow::builder().application(app).title("Menús de elemento").default_width(900).default_height(height).build();

    let table = action(
        &window,
        &[
            "table-row-above",
            "table-row-below",
            "table-column-left",
            "table-column-right",
            "table-row-delete",
            "table-column-delete",
            "table-style",
            "table-convert",
            "cells-merge",
            "cells-split",
            "cell-color",
        ],
        &["table-header", "table-total", "table-banded"],
    );
    let image = action(&window, &["image-position", "image-delete"], &[]);
    let shape = action(&window, &["shape-fill", "shape-outline", "shape-delete"], &[]);
    action(&window, &["insert"], &[]);

    let bar = gtk::Box::builder().spacing(3).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
    let name = |text: &str| gtk::Label::builder().label(text).css_classes(["dim-label"]).margin_start(9).margin_end(6).build();
    bar.append(&name("Stem"));
    bar.append(&stem_table().button("stem-table-symbolic"));
    bar.append(&image_menu().button("insert-image-symbolic"));
    bar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    bar.append(&name("Petal"));
    bar.append(&petal_table().button("petal-table-symbolic"));
    bar.append(&shape_menu().button("petal-shapes-symbolic"));

    let middle = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).halign(gtk::Align::End).valign(gtk::Align::Start).margin_top(24).margin_end(24).build();
    for (label, actions) in [("Tabla seleccionada", table), ("Imagen seleccionada", image), ("Forma seleccionada", shape)] {
        let check = gtk::CheckButton::with_label(label);
        let set = move |on: bool| actions.iter().for_each(|a| a.set_enabled(on));
        set(false);
        check.connect_toggled(move |c| set(c.is_active()));
        check.set_active(std::env::var("SELECCION").is_ok_and(|v| label.to_lowercase().starts_with(&v)));
        middle.append(&check);
    }

    let view = adw::ToolbarView::builder().content(&middle).bottom_bar_style(adw::ToolbarStyle::RaisedBorder).build();
    view.add_top_bar(&adw::HeaderBar::new());
    view.add_bottom_bar(&bar);
    window.set_content(Some(&view));
    window.present();
}

/// Acciones que solo escriben su nombre; las segundas guardan si están puestas.
fn action(window: &adw::ApplicationWindow, plain: &[&'static str], switches: &[&'static str]) -> Vec<gio::SimpleAction> {
    let plain = plain.iter().map(|name| gio::SimpleAction::new(name, None));
    let switches =
        switches.iter().map(|name| gio::SimpleAction::new_stateful(name, None, &(*name == "table-header" && std::env::var("SELECCION").is_ok_and(|v| v == "tabla")).to_variant()));
    let all: Vec<_> = plain.chain(switches).collect();
    for action in &all {
        action.connect_activate(|action, _| {
            if let Some(on) = action.state().and_then(|s| s.get::<bool>()) {
                action.set_state(&(!on).to_variant());
            }
            println!("{}", action.name());
        });
        window.add_action(action);
    }
    all
}

fn stem_table() -> ElementMenu {
    let menu = ElementMenu::new("Tabla");
    menu.submenu("Estilo").command("Sin estilo", "win.table-style");
    let rows = menu.submenu("Filas y columnas");
    rows.switch("Fila de encabezado", "win.table-header");
    rows.switch("Fila de totales", "win.table-total");
    rows.switch("Filas con bandas", "win.table-banded");
    menu.home().command("Convertir en celdas normales", "win.table-convert");
    menu.insert().command("Insertar tabla", "win.insert");
    menu
}

fn petal_table() -> ElementMenu {
    let menu = ElementMenu::new("Tabla");
    let rows = menu.submenu("Filas y columnas");
    rows.command("Insertar fila encima", "win.table-row-above");
    rows.command("Insertar fila debajo", "win.table-row-below");
    rows.command("Insertar columna a la izquierda", "win.table-column-left");
    rows.command("Insertar columna a la derecha", "win.table-column-right");
    rows.command("Eliminar fila", "win.table-row-delete");
    rows.command("Eliminar columna", "win.table-column-delete");
    menu.submenu("Color de celda").command("Sin relleno", "win.cell-color");
    menu.home().switch("Fila de encabezado", "win.table-header");
    menu.home().switch("Filas alternas", "win.table-banded");
    menu.home().command("Combinar celdas", "win.cells-merge");
    menu.home().command("Dividir celda", "win.cells-split");
    menu.insert().heading("Insertar tabla");
    let grid = gtk::Grid::builder().halign(gtk::Align::Center).row_spacing(3).column_spacing(3).margin_bottom(6).build();
    for i in 0..35 {
        let cell = gtk::Button::builder().width_request(24).height_request(18).action_name("win.insert").tooltip_text(format!("{} × {}", i % 7 + 1, i / 7 + 1)).build();
        cell.add_css_class("size-cell");
        grid.attach(&cell, i % 7, i / 7, 1, 1);
    }
    let css = gtk::CssProvider::new();
    css.load_from_string("button.size-cell { padding: 0; min-width: 0; min-height: 0; border-radius: 5px; }");
    gtk::style_context_add_provider_for_display(&grid.display(), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    menu.insert().widget(&grid);
    menu
}

fn image_menu() -> ElementMenu {
    let menu = ElementMenu::new("Imagen");
    let position = menu.submenu("Posición");
    position.command("Mover y cambiar de tamaño con las celdas", "win.image-position");
    position.command("Mover con las celdas", "win.image-position");
    position.command("Fija", "win.image-position");
    menu.home().command("Eliminar imagen", "win.image-delete");
    menu.insert().command("Insertar imagen…", "win.insert");
    menu
}

fn shape_menu() -> ElementMenu {
    let menu = ElementMenu::new("Forma");
    menu.submenu("Relleno").command("Sin relleno", "win.shape-fill");
    menu.submenu("Contorno").command("Sin contorno", "win.shape-outline");
    menu.home().command("Eliminar forma", "win.shape-delete");
    menu.insert().command("Insertar rectángulo", "win.insert");
    menu.insert().command("Insertar elipse", "win.insert");
    menu
}
