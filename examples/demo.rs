//! La barra y los menús de Stem y Petal, sin sus documentos.
//! `cargo run --example demo` enseña los de Stem; con `APP=petal`, los de Petal.
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::{Rc, Weak},
};

use adw::prelude::*;
use gtk::{gio, glib};
use posy_ui::{
    About, Color, ElementMenu, FileWatch, Group, History, LossesButton, Palette, Placement, Room, Stamp, Tool, Toolbar, Zoom,
    dialogs::{self, Unsaved},
    icons, shortcuts,
};

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.frandavid100.posy.demo").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &adw::Application) {
    gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap()).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/icons"));
    let size = |name: &str, default| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
    let petal = std::env::var("APP").is_ok_and(|v| v == "petal");
    let title = if petal { "Petal, de prueba" } else { "Stem, de prueba" };
    let window = adw::ApplicationWindow::builder().application(app).title(title).default_width(size("ANCHO", 900)).default_height(size("ALTO", 620)).build();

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
    let chart = action(&window, &["chart-type", "chart-elements", "chart-swap", "chart-delete"], &[]);
    let shape = action(&window, &["shape-fill", "shape-outline", "shape-delete"], &[]);
    let edit = action(&window, &["insert", "note", "link"], &["bold", "italic", "underline", "textbox"]);
    edit.iter().for_each(|a| a.set_enabled(true));

    let bar = if petal { petal_bar() } else { stem_bar() };
    // `BARRA` hace de preferencias guardadas.
    bar.set_customizable(&std::env::var("BARRA").unwrap_or_default(), |saved| println!("barra {saved}"));

    let middle = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).halign(gtk::Align::Center).valign(gtk::Align::Start).margin_top(24).build();
    let first = gtk::CheckButton::with_label("Nada seleccionado");
    first.set_active(true);
    middle.append(&first);
    let other = if petal { ("Una forma", "shape", shape) } else { ("Un gráfico", "chart", chart) };
    for (label, subject, actions) in [("Una tabla", "table", table), ("Una imagen", "image", image), other] {
        actions.iter().for_each(|a| a.set_enabled(false));
        let check = gtk::CheckButton::builder().label(label).group(&first).build();
        let bar = bar.clone();
        check.connect_toggled(move |c| {
            actions.iter().for_each(|a| a.set_enabled(c.is_active()));
            bar.follow(c.is_active().then_some(subject));
        });
        check.set_active(std::env::var("SELECCION").is_ok_and(|v| v == subject));
        middle.append(&check);
    }

    let view = adw::ToolbarView::builder().content(&middle).bottom_bar_style(adw::ToolbarStyle::RaisedBorder).build();
    view.add_top_bar(&header(&window));
    let watch = watched();
    view.add_top_bar(&watch.root);
    view.add_bottom_bar(&bar.root);
    window.set_content(Some(&view));
    window.set_size_request(300, 200);
    window.present();
    let which = std::env::var("DIALOGO").unwrap_or_default();
    match which.as_str() {
        "" => {}
        "barra" => return bar.customize(&window),
        _ => {
            let window = window.clone();
            glib::spawn_future_local(async move { dialog(&window, &which).await });
        }
    }
    window.connect_destroy(move |_| {
        let _ = &watch;
    });
}

/// `ARCHIVO` es un archivo que cambiar desde fuera; con `SIN_GUARDAR`, el documento también ha
/// cambiado, y con `AUTOGUARDADO` la app guarda sola.
fn watched() -> Rc<FileWatch> {
    let path = std::env::var("ARCHIVO").ok().map(std::path::PathBuf::from);
    let this: Rc<OnceCell<Weak<FileWatch>>> = Rc::default();
    let (weak, file) = (this.clone(), path.clone());
    let reload = move || {
        println!("recargar");
        if let (Some(watch), Some(path)) = (weak.get().and_then(|w| w.upgrade()), &file) {
            watch.follow(Some((path, Stamp::of(path))));
        }
    };
    let watch = Rc::new(FileWatch::new(|| std::env::var_os("SIN_GUARDAR").is_some(), reload, || println!("guardar una copia")));
    let _ = this.set(Rc::downgrade(&watch));
    watch.set_autosave(std::env::var_os("AUTOGUARDADO").is_some());
    watch.follow(path.as_deref().map(|path| (path, Stamp::of(path))));
    watch
}

/// Un diálogo con datos inventados, según `DIALOGO`, y su respuesta.
async fn dialog(window: &adw::ApplicationWindow, which: &str) {
    let file = |name: &str, place: Option<&str>| Unsaved { name: name.into(), place: place.map(Into::into) };
    match which {
        "atajos" => help(window),
        "acerca" => about(window),
        "cerrar" => println!("{:?}", dialogs::ask_save(window, "gastos.xlsx").await),
        "varios" => {
            let files = [file("gastos.xlsx", Some("/home/ana/Documentos/gastos.xlsx")), file("Libro sin título", None), file("Libro sin título", None)];
            println!("{:?}", dialogs::ask_save_all(window, &files).await);
        }
        "guardar" => println!("{:?}", dialogs::save_failed(window, "gastos.xlsx", "No queda espacio en el disco.").await),
        "abrir" => dialogs::open_failed(window, "gastos.xlsx", "El archivo está dañado o tiene contenido que Stem no puede leer.").await,
        "abrir-contraseña" => {
            let mut wrong = false;
            while let Some(password) = dialogs::ask_password(window, "gastos.xlsx", wrong).await {
                wrong = password != "posy";
                println!("{}", if wrong { "no es esa" } else { "abierto" });
                if !wrong {
                    break;
                }
            }
        }
        "cambiado" => println!("{:?}", dialogs::ask_changed(window, "gastos.xlsx").await),
        "contraseña" => println!("{:?}", dialogs::ask_protection(window, false, "").await),
        "cambiar-contraseña" => println!("{:?}", dialogs::ask_protection(window, true, "").await),
        "perdidas" => {
            let reason = "Estas segmentaciones filtran una tabla que ha cambiado o ya no está.";
            println!("{:?}", dialogs::ask_losses(window, reason, &["Mes".into(), "Categoría".into()], true).await);
        }
        _ => {
            let reason = "Esta versión todavía puede perder contenido al guardar, como algunos gráficos SmartArt o los datos de los gráficos.";
            println!("{:?}", dialogs::ask_losses(window, reason, &[], false).await);
        }
    }
}

/// Los atajos de cada app, en resumen.
fn help(window: &adw::ApplicationWindow) {
    let petal = std::env::var("APP").is_ok_and(|v| v == "petal");
    let file = vec![
        ("Nuevo", "<Control>n"),
        ("Abrir…", "<Control>o"),
        ("Guardar", "<Control>s"),
        ("Guardar como…", "<Control><Shift>s"),
        ("Imprimir…", "<Control>p"),
        ("Cerrar", "<Control>w"),
        ("Deshacer", "<Control>z"),
        ("Rehacer", "<Control><Shift>z"),
        ("Buscar", "<Control>f"),
    ];
    let own = if petal {
        ("Presentación", vec![("Presentar", "F5"), ("Presentar desde esta diapositiva", "<Shift>F5"), ("Diapositiva nueva", "<Control>m")])
    } else {
        let edges = "<Control>Left <Control>Right";
        ("Celdas", vec![("Editar la celda", "F2"), ("Rellenar la selección", "<Control>Return"), ("Hasta el borde de los datos", edges)])
    };
    let interface = vec![
        ("Mostrar u ocultar el panel lateral", "F9"),
        ("Aumentar zoom", "<Control>plus"),
        ("Disminuir zoom", "<Control>minus"),
        ("Menú principal", "F10"),
        ("Atajos de teclado", "<Control>question"),
    ];
    shortcuts::show(window, &[("Archivo", file), own, ("Interfaz", interface)]);
}

fn about(window: &adw::ApplicationWindow) {
    let petal = std::env::var("APP").is_ok_and(|v| v == "petal");
    let (name, id, comments) = if petal {
        ("Petal", "io.github.frandavid100.petal", "Presentaciones para GNOME, con el motor DeckCraft.")
    } else {
        ("Stem", "io.github.frandavid100.stem", "Hojas de cálculo para GNOME, con el motor GridCraft.")
    };
    let repository = format!("https://github.com/frandavid100/{}", name.to_lowercase());
    let developer = std::env::var("AUTOR").unwrap_or_else(|_| "Ana".into());
    let news = ["Primera versión de prueba."];
    About { name, id, version: "0.1.0", developer: &developer, comments, repository: Some(&repository), news: &news }.show(window);
}

/// La cabecera, con una historia inventada. `PASOS` dice cuántos pasos tiene.
fn header(window: &adw::ApplicationWindow) -> adw::HeaderBar {
    let names = ["Negrita", "Texto escrito", "Texto escrito", "Texto escrito", "Color de relleno", "Insertar tabla", "Bordes", "Combinar celdas"];
    let count = std::env::var("PASOS").ok().and_then(|v| v.parse().ok()).unwrap_or(names.len());
    // Lo hecho y lo deshecho, con lo más reciente al final.
    let done: Vec<&str> = names.iter().rev().cycle().take(count).copied().collect();
    let stacks = Rc::new(RefCell::new([done, vec![]]));
    let actions = ["undo", "redo"].map(|name| gio::SimpleAction::new(name, None));
    actions[1].set_enabled(false);
    actions[0].set_enabled(count > 0);
    let travel = {
        let (stacks, actions) = (stacks.clone(), actions.clone());
        move |redo: bool, count: usize| {
            println!("{} {count}", if redo { "rehacer" } else { "deshacer" });
            let mut stacks = stacks.borrow_mut();
            for _ in 0..count {
                if let Some(step) = stacks[redo as usize].pop() {
                    stacks[!redo as usize].push(step);
                }
            }
            actions.iter().zip(stacks.iter()).for_each(|(action, steps)| action.set_enabled(!steps.is_empty()));
        }
    };
    for (redo, action) in [false, true].into_iter().zip(&actions) {
        let travel = travel.clone();
        action.connect_activate(move |_, _| travel(redo, 1));
        window.add_action(action);
    }
    let undone = actions[1].clone();
    let app = window.application().unwrap();
    app.set_accels_for_action("win.undo", &["<Control>z"]);
    app.set_accels_for_action("win.shortcuts", &["<Control>question"]);
    app.set_accels_for_action("win.redo", &["<Control><Shift>z"]);

    let steps = move |redo: bool| {
        let stacks = stacks.borrow();
        let steps: Vec<_> = stacks[redo as usize].iter().rev().collect();
        // Lo escrito de seguido sale en una sola fila.
        steps.iter().enumerate().map(|(i, step)| (**step != "Texto escrito" || steps.get(i + 1) != Some(step)).then(|| step.to_string())).collect()
    };
    let history = History::new("win.undo", "win.redo", steps, travel);
    for (width, room) in [(560, Room::Buttons), (400, Room::Menu)] {
        let point = adw::Breakpoint::new(adw::BreakpointCondition::parse(&format!("max-width: {width}sp")).unwrap());
        history.set_room_at(&point, room);
        window.add_breakpoint(point);
    }

    let (zoom, first) = (zoom(window), gio::Menu::new());
    first.append_item(&Zoom::item());
    let menu = gio::Menu::new();
    menu.append_section(None, &first);
    menu.append_section(None, &history.menu);
    let file = gio::Menu::new();
    for (name, keys) in [("Guardar", "<Control>s"), ("Guardar como…", "<Control><Shift>s"), ("Exportar a PDF…", ""), ("Imprimir…", "<Control>p")] {
        let item = gio::MenuItem::new(Some(name), Some("win.insert"));
        item.set_attribute_value("accel", Some(&keys.to_variant()));
        file.append_item(&item);
    }
    menu.append_section(None, &file);
    let last = gio::Menu::new();
    for (name, action, run) in [("Atajos de teclado", "shortcuts", help as fn(&adw::ApplicationWindow)), ("Acerca de", "about", about)] {
        last.append(Some(name), Some(&format!("win.{action}")));
        let action = gio::SimpleAction::new(action, None);
        let weak = window.downgrade();
        action.connect_activate(move |_, _| run(&weak.upgrade().unwrap()));
        window.add_action(&action);
    }
    menu.append_section(None, &last);
    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    zoom.attach(&popover);
    let header = adw::HeaderBar::new();
    header.pack_start(&history.root);
    // Con `REPETIR`, lo hecho se puede repetir cuando no queda nada que rehacer.
    if std::env::var("REPETIR").is_ok() {
        let repeat = gio::SimpleAction::new("repeat", None);
        repeat.connect_activate(|_, _| println!("repetir 1"));
        window.add_action(&repeat);
        app.set_accels_for_action("win.repeat", &["F4"]);
        let recent = || ["Combinar celdas", "Bordes", "Negrita", "Color de relleno", "Cursiva"].map(String::from).to_vec();
        history.set_repeat("win.repeat", recent, |count| println!("repetir {count}"));
        history.show_repeat(!undone.is_enabled());
        undone.connect_enabled_notify(move |redo| history.show_repeat(!redo.is_enabled()));
    }
    let losses = LossesButton::new("win.insert");
    if std::env::var("AVISOS").is_ok() {
        let parts = ["Segmentación de datos «Mes»", "Segmentación de datos «Categoría»", "Escala de tiempo"].map(String::from);
        losses.show("Stem no muestra estas partes como Excel, y al guardar el libro se pierden:", &parts);
    }
    header.pack_end(&gtk::MenuButton::builder().icon_name("view-more-symbolic").popover(&popover).tooltip_text("Menú del documento").build());
    header.pack_end(&losses.root);
    header
}

/// El zoom de Stem no se ajusta a nada; el de Petal, a la ventana.
fn zoom(window: &adw::ApplicationWindow) -> Rc<Zoom> {
    let petal = std::env::var("APP").is_ok_and(|v| v == "petal");
    let fits: &[_] = if petal { &[("Ajustar a la ventana", "win.zoom(0)")] } else { &[] };
    let zoom = Rc::new(Zoom::new("win.zoom-out", "win.zoom-in", fits, |percent| format!("win.zoom({percent})")));
    let current = Rc::new(Cell::new(100));
    let set = {
        let (zoom, current) = (zoom.clone(), current.clone());
        move |percent: i32| {
            // Ajustado a la ventana, un valor cualquiera.
            current.set(if percent == 0 { 88 } else { percent.clamp(25, 400) });
            println!("zoom {}", current.get());
            zoom.set(current.get().into());
        }
    };
    let to = gio::SimpleAction::new("zoom", Some(glib::VariantTy::INT32));
    let choose = set.clone();
    to.connect_activate(move |_, percent| choose(percent.and_then(|p| p.get()).unwrap_or(100)));
    window.add_action(&to);
    for (name, by) in [("zoom-out", -10), ("zoom-in", 10)] {
        let action = gio::SimpleAction::new(name, None);
        let (set, current) = (set.clone(), current.clone());
        action.connect_activate(move |_, _| set(current.get() + by));
        window.add_action(&action);
    }
    zoom
}

/// Un menú con una sola opción, donde la app pondría el suyo.
fn sample(title: &str, icon: &str) -> gtk::MenuButton {
    let menu = ElementMenu::new(title);
    menu.home().command("De muestra", "win.insert");
    menu.button(icon)
}

/// El primer botón lleva fondo.
fn first(id: &'static str, name: &str, text: &str) -> Tool {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&gtk::Label::builder().label(text).width_chars(10).build());
    line.append(&gtk::Image::from_icon_name("pan-up-symbolic"));
    let button = sample(name, "");
    button.set_child(Some(&line));
    button.remove_css_class("flat");
    Tool::new(id, "", name, &button).placed(Placement::Always)
}

fn text_group(first: Tool) -> Group {
    let always = |id, icon, label: &str, action: &str| Tool::toggle(id, icon, label, action).placed(Placement::Always);
    let size = gtk::SpinButton::with_range(1.0, 409.0, 1.0);
    size.set_value(11.0);
    size.set_sensitive(std::env::var("SIN_TEXTO").is_err());
    Group::new(
        "Texto",
        vec![
            first,
            always("bold", "format-text-bold-symbolic", "Negrita", "win.bold"),
            always("italic", "format-text-italic-symbolic", "Cursiva", "win.italic"),
            always("underline", "format-text-underline-symbolic", "Subrayado", "win.underline"),
            Tool::new("size", icons::FONT_SIZE, "Tamaño de letra", &size),
            Tool::new("text", icons::TEXT, "Texto", &sample("Texto", icons::TEXT)),
        ],
    )
}

fn plain(id: &'static str, icon: &'static str, label: &str) -> Tool {
    Tool::new(id, icon, label, &sample(label, icon))
}

/// Los colores del tema de Office, o los de `TEMA`, separados por comas.
fn palette(none: &str) -> gtk::Box {
    let own = Rc::new(OnceCell::<Palette>::new());
    // La paleta vive lo mismo que la app de prueba.
    std::mem::forget(own.clone());
    let palette = own.clone();
    let palette = palette.get_or_init(|| {
        let own = Rc::downgrade(&own);
        Palette::new(none, move |color| {
            match color {
                Color::Fixed(color) => println!("{color}"),
                color => println!("{color:?}"),
            }
            if let Some(palette) = own.upgrade().as_ref().and_then(|own| own.get()) {
                palette.set_current(Some(color));
            }
        })
    });
    let theme = std::env::var("TEMA").unwrap_or("#FFFFFF,#000000,#E7E6E6,#44546A,#4472C4,#ED7D31,#A5A5A5,#FFC000,#5B9BD5,#70AD47".into());
    let theme: Vec<_> = theme.split(',').map(|color| gtk::gdk::RGBA::parse(color).unwrap()).collect();
    palette.set_theme(&theme.try_into().unwrap());
    palette.root.clone()
}

fn colors(id: &'static str, name: &str) -> Tool {
    let menu = ElementMenu::new(name);
    menu.home().widget(&palette("Sin relleno"));
    Tool::menu(id, icons::FILL, &menu)
}

fn stem_bar() -> std::rc::Rc<Toolbar> {
    let summary = gtk::MenuButton::builder().child(&gtk::Label::new(Some("Suma: 265"))).direction(gtk::ArrowType::Up).css_classes(["flat"]).width_request(110).build();
    let menu = ElementMenu::new("Resumen de la selección");
    menu.home().command("Promedio: 88,33", "win.insert");
    summary.set_popover(Some(&menu.popover));
    Toolbar::new(
        vec![
            text_group(first("format", "Formato de número", "General")),
            Group::new(
                "Celdas",
                vec![
                    colors("fill", "Color de relleno"),
                    plain("borders", "stem-borders-symbolic", "Bordes"),
                    plain("align", "format-justify-left-symbolic", "Alineación"),
                    plain("functions", "stem-sum-symbolic", "Funciones"),
                ],
            ),
            Group::new(
                "Elementos",
                vec![
                    Tool::menu("table", icons::TABLE, &stem_table()).of("table"),
                    plain("table-style", "stem-table-style-symbolic", "Estilo de tabla").only_of("table"),
                    Tool::toggle("table-total", "stem-table-total-symbolic", "Fila de totales", "win.table-total").only_of("table"),
                    Tool::menu("chart", icons::CHART, &chart_menu()).of("chart"),
                    plain("chart-type", "stem-chart-type-symbolic", "Tipo de gráfico").only_of("chart"),
                    Tool::button("chart-swap", "stem-swap-symbolic", "Intercambiar filas y columnas", "win.chart-swap").only_of("chart"),
                    Tool::menu("image", icons::IMAGE, &image_menu()).of("image"),
                    Tool::button("image-delete", "user-trash-symbolic", "Eliminar imagen", "win.image-delete").only_of("image"),
                    Tool::button("note", "stem-note-symbolic", "Nota…", "win.note").placed(Placement::More),
                    Tool::button("link", icons::LINK, "Enlace…", "win.link").placed(Placement::More),
                ],
            ),
        ],
        Some(Tool::new("summary", "", "Resumen de la selección", &summary)),
    )
}

fn petal_bar() -> std::rc::Rc<Toolbar> {
    Toolbar::new(
        vec![
            text_group(first("slide", "Diapositiva", "Diapositiva")),
            Group::new("Párrafo", vec![plain("align", "format-justify-left-symbolic", "Alineación"), plain("list", "view-list-bullet-symbolic", "Listas")]),
            Group::new(
                "Elementos",
                vec![
                    Tool::toggle("textbox", "petal-textbox-symbolic", "Cuadro de texto", "win.textbox"),
                    Tool::menu("image", icons::IMAGE, &image_menu()).of("image"),
                    Tool::button("image-delete", "user-trash-symbolic", "Eliminar imagen", "win.image-delete").only_of("image"),
                    Tool::menu("shape", icons::SHAPE, &shape_menu()).of("shape"),
                    colors("shape-fill", "Relleno").only_of("shape"),
                    Tool::menu("table", icons::TABLE, &petal_table()).of("table"),
                    colors("cell-color", "Color de celda").only_of("table"),
                    Tool::button("cells-merge", icons::MERGE, "Combinar celdas", "win.cells-merge").only_of("table"),
                    plain("arrange", "petal-arrange-symbolic", "Organizar"),
                ],
            ),
        ],
        None,
    )
}

fn chart_menu() -> ElementMenu {
    let menu = ElementMenu::new("Gráfico");
    menu.submenu("Tipo").command("Columnas", "win.chart-type");
    menu.submenu("Elementos").command("Leyenda", "win.chart-elements");
    menu.home().command("Intercambiar filas y columnas", "win.chart-swap");
    menu.home().command("Eliminar gráfico", "win.chart-delete");
    menu.insert().command("Insertar gráfico", "win.insert");
    menu
}

/// Acciones que solo escriben su nombre; las segundas guardan si están puestas.
fn action(window: &adw::ApplicationWindow, plain: &[&'static str], switches: &[&'static str]) -> Vec<gio::SimpleAction> {
    let plain = plain.iter().map(|name| gio::SimpleAction::new(name, None));
    let switches =
        switches.iter().map(|name| gio::SimpleAction::new_stateful(name, None, &(*name == "table-header" && std::env::var("SELECCION").is_ok_and(|v| v == "table")).to_variant()));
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
    menu.submenu("Color de celda").widget(&palette("Sin relleno"));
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
    menu.submenu("Relleno").widget(&palette("Sin relleno"));
    menu.submenu("Contorno").widget(&palette("Sin contorno"));
    menu.home().command("Eliminar forma", "win.shape-delete");
    menu.insert().command("Insertar rectángulo", "win.insert");
    menu.insert().command("Insertar elipse", "win.insert");
    menu
}
