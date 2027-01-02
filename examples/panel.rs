//! El panel lateral de Stem, sin sus documentos; con `APP=petal`, el de Petal.
//! `VISTA` elige lo que se ve al abrir: inicio, recientes, candado, hojas, estructura, revision, comentario, nota, comparar, motivo o buscar.
use std::rc::Rc;

use adw::prelude::*;
use gtk::{cairo, gdk, gio, glib, graphene};
use posy_ui::{
    Sidebar, View,
    assistant::Assistant,
    icons,
    outline::Item,
    review::{Act, Finding, Kind, Reply},
    search::{self, Hit, Search},
    start::{self, Card, Choice},
    thread::Header,
};

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.frandavid100.posy.panel").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &adw::Application) {
    gtk::IconTheme::for_display(&gdk::Display::default().unwrap()).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/icons"));
    let size = |name: &str, default| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
    let petal = std::env::var("APP").is_ok_and(|v| v == "petal");
    let sidebar = Rc::new(Sidebar::new(if petal { "Diapositivas" } else { "Hojas" }));
    let names: [&str; 4] = if petal { ["Un jardín para las abejas", "Qué plantar", "Agua y refugio", "Calendario"] } else { ["Gastos", "Plantas", "Cosecha", "Riego"] };

    // `BUSCA` es lo que se busca al abrir, y `REEMPLAZA`, el texto nuevo.
    let find = gtk::ToggleButton::builder().icon_name("edit-find-symbolic").tooltip_text("Buscar").build();
    sidebar.header.pack_start(&find);
    sidebar.header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").tooltip_text("Menú principal").build());
    let search = searching(petal);
    sidebar.set_search(&search.root);
    find.connect_toggled(glib::clone!(
        #[weak]
        sidebar,
        #[weak]
        search,
        move |find| {
            sidebar.set_searching(find.is_active());
            if find.is_active() {
                search.start(false);
            }
        }
    ));
    let close = find.clone();
    connect_search(&search, petal, move || close.set_active(false));
    sidebar.connect_view(move |view| {
        println!("vista {view:?}");
        find.set_active(view == View::Search);
    });

    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    for (i, name) in names.iter().enumerate() {
        let picture =
            gtk::Picture::builder().paintable(&drawing(petal, i, 190.0)).halign(gtk::Align::Center).overflow(gtk::Overflow::Hidden).css_classes(["posy-thumbnail"]).build();
        picture.set_size_request(190, if petal { 107 } else { 118 });
        let row = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(6).margin_bottom(6).build();
        row.append(&picture);
        row.append(&gtk::Label::new(Some(&if petal { (i + 1).to_string() } else { name.to_string() })));
        list.append(&row);
    }
    list.select_row(list.row_at_index(0).as_ref());
    sidebar.set_pages(&list);
    let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label(if petal { "Nueva diapositiva" } else { "Hoja nueva" }).build();
    sidebar.set_add(&gtk::Button::builder().child(&add).build());

    fill_start(&sidebar, petal);
    fill_outline(&sidebar, petal, &names);
    fill_review(&sidebar, petal, false);

    let page = gtk::Picture::builder().paintable(&drawing(petal, 0, 900.0)).content_fit(gtk::ContentFit::Contain).can_shrink(true).build();
    page.set_margin_start(24);
    page.set_margin_end(24);
    let header = adw::HeaderBar::new();
    let view = adw::ToolbarView::builder().content(&page).build();
    view.add_top_bar(&header);
    let split = adw::OverlaySplitView::builder().sidebar(&sidebar.root).content(&view).min_sidebar_width(240.0).max_sidebar_width(240.0).build();
    let show = gtk::ToggleButton::builder().icon_name("sidebar-show-symbolic").tooltip_text("Panel lateral").build();
    split.bind_property("show-sidebar", &show, "active").bidirectional().sync_create().build();
    header.pack_start(&show);

    let which = std::env::var("VISTA").unwrap_or_default();
    let title = match (which.as_str(), petal) {
        ("inicio" | "recientes" | "candado", true) => "Presentación sin título",
        ("inicio" | "recientes" | "candado", false) => "Libro sin título",
        (_, true) => "Un jardín para las abejas.pptx",
        _ => "El huerto de la azotea.xlsx",
    };
    let window = adw::ApplicationWindow::builder().application(app).title(title).default_width(size("ANCHO", 900)).default_height(size("ALTO", 640)).content(&split).build();
    window.set_size_request(360, 200);
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 620sp").unwrap());
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(narrow);
    match which.as_str() {
        "inicio" | "recientes" | "candado" => {
            page.set_paintable(Some(&drawing(petal, 9, 900.0)));
            sidebar.set_starting(true);
        }
        "estructura" => sidebar.show(View::Outline),
        "revision" => sidebar.show(View::Review),
        "comentario" => drop(sidebar.reveal("c1")),
        "nota" => drop(sidebar.reveal("n1")),
        "buscar" => {
            sidebar.show(View::Search);
            search.entry.set_text(&std::env::var("BUSCA").unwrap_or_default());
            search.start(std::env::var_os("REEMPLAZA").is_some());
        }
        "comparar" | "motivo" => {
            fill_review(&sidebar, petal, true);
            sidebar.show(View::Review);
        }
        _ => {}
    }
    // El panel dura lo que la ventana.
    window.connect_destroy(move |_| {
        let _ = (&sidebar, &search);
    });
    window.present();
}

fn searching(petal: bool) -> Rc<Search> {
    Rc::new(if petal {
        Search::new("Buscar en la presentación", "Palabras completas", &[])
    } else {
        Search::new("Buscar en el libro", "Celdas completas", &["Todo el libro", "Esta hoja", "Celdas seleccionadas"])
    })
}

/// Busca en unos pocos textos: el nombre de la hoja o si está en las notas, el sitio y el texto.
fn connect_search(search: &Rc<Search>, petal: bool, close: impl Fn() + 'static) {
    let texts: &[(&str, &str, &str)] = if petal {
        &[
            ("", "1", "Un jardín para las abejas"),
            ("", "1", "Flores de marzo a octubre en el jardín"),
            ("", "2", "Cada jardín necesita plantas de la zona"),
            ("notas", "2", "Preguntar quién tiene jardín o balcón"),
            ("", "3", "Agua en un rincón del jardín"),
            ("", "4", "Marzo: preparar el jardín"),
            ("notas", "4", "Repartir el calendario"),
        ]
    } else {
        &[
            ("Gastos", "A5", "Abono de marzo"),
            ("Gastos", "A9", "Abono para los tomates"),
            ("Gastos", "C5", "Incluye el abono de abril"),
            ("Plantas", "D3", "Tomate: abono cada 15 días"),
            ("Plantas", "D7", "Sin abono"),
            ("Riego", "B2", "Regar después del abono"),
        ]
    };
    let texts = Rc::new(std::cell::RefCell::new(texts.iter().map(|(a, b, c)| (*a, *b, c.to_string())).collect::<Vec<_>>()));
    // En qué texto está cada resultado.
    let found = Rc::new(std::cell::RefCell::new(Vec::new()));
    search.connect_find(glib::clone!(
        #[weak]
        search,
        #[strong]
        texts,
        #[strong]
        found,
        move |query| {
            let texts = texts.borrow();
            let hits = texts.iter().enumerate().filter_map(|(i, (at, place, text))| {
                let range = search::first(text, &query.text, query.match_case).filter(|r| !query.whole || petal || r.len() == text.len())?;
                let hit = Hit {
                    text: text.clone(),
                    range,
                    place: place.to_string(),
                    place_name: if petal { format!("Diapositiva {place}") } else { format!("{at}, {place}") },
                    icon: (*at == "notas").then(|| (icons::COMMENT, "Notas del orador".into())),
                    group: if petal { String::new() } else { at.to_string() },
                };
                Some((i, hit))
            });
            let (places, hits): (Vec<_>, Vec<_>) = hits.unzip();
            found.replace(places);
            search.set(hits);
        }
    ));
    let weak = Rc::downgrade(search);
    search.connect_act(move |act| {
        println!("{act:?}");
        let Some(search) = weak.upgrade() else { return };
        let query = search.query();
        let change = |which: &[usize], with: &str| {
            for i in which {
                let text = &mut texts.borrow_mut()[*i].2;
                if let Some(range) = search::first(text, &query.text, query.match_case) {
                    text.replace_range(range, with);
                }
            }
            search.refresh();
        };
        match act {
            search::Act::Go(_) => {}
            search::Act::Replace(i, with) => change(&[found.borrow()[i]], &with),
            search::Act::ReplaceAll(with) => change(&found.borrow(), &with),
            search::Act::Close => close(),
        }
    });
}

fn fill_start(sidebar: &Rc<Sidebar>, petal: bool) {
    let card = |id: &str, name: &str, detail: Option<&str>| Card { id: id.into(), name: name.into(), detail: detail.map(Into::into) };
    let (saved, templates): (_, [&str; 2]) = if petal { ("Charla del vivero", ["Clase", "Informe breve"]) } else { ("Cuentas del vivero", ["Presupuesto", "Lista de tareas"]) };
    let recent: [(&str, &str); 8] = if petal {
        [
            ("Un jardín para las abejas.pptx", "Documentos"),
            ("Charla del vivero.pptx", "Vivero"),
            ("Plantas de interior.pptx", "Vivero"),
            ("Reunión de vecinos.pptx", "Escritorio"),
            ("Curso de poda, primera parte.pptx", "Cursos"),
            ("Curso de poda, segunda parte.pptx", "Cursos"),
            ("Aves del parque.odp", "Descargas"),
            ("Presupuesto 2027.pptx", "Documentos"),
        ]
    } else {
        [
            ("El huerto de la azotea.xlsx", "Documentos"),
            ("Cuentas del vivero.xlsx", "Vivero"),
            ("Riego por semanas.ods", "Vivero"),
            ("Gastos de la comunidad.xlsx", "Escritorio"),
            ("Lista de semillas, primavera y verano.xlsx", "Huerto"),
            ("Cosecha 2025.xlsx", "Huerto"),
            ("Socios.csv", "Descargas"),
            ("Presupuesto 2027.xlsx", "Documentos"),
        ]
    };
    // `VISTA=recientes`: sin nada que recuperar ni plantillas. `SIN_RECIENTES` los quita.
    if std::env::var_os("SIN_RECIENTES").is_none() {
        use start::Kind::Recent;
        sidebar.start.set(Recent, recent.iter().map(|(name, folder)| card(name, name, Some(folder))).collect());
        // La última tiene contraseña, y la penúltima aún no tiene miniatura.
        for (i, (name, _)) in recent.iter().enumerate().take(6) {
            if std::env::var_os("VERTICAL").is_some() {
                sidebar.start.set_preview(Recent, name, &sheet(i));
            } else {
                sidebar.start.set_preview(Recent, name, &drawing(petal, [0, 2, 3, 1, 4, 5][i], 190.0));
            }
        }
        sidebar.start.set_locked(Recent, recent[7].0);
    }
    let only = std::env::var("VISTA").is_ok_and(|v| v == "recientes");
    let mut copies = vec![card("1", saved, Some("29/12/26 13:52"))];
    // `VISTA=candado`: una de las copias tiene contraseña.
    if std::env::var("VISTA").is_ok_and(|v| v == "candado") {
        copies.insert(0, card("2", if petal { "Notas del curso" } else { "Nóminas" }, Some("29/12/26 14:10")));
    }
    if only {
        copies.clear();
    }
    sidebar.start.set(start::Kind::Recovery, copies);
    sidebar.start.set_locked(start::Kind::Recovery, "2");
    sidebar.start.set_preview(start::Kind::Recovery, "1", &drawing(petal, 2, 190.0));
    sidebar.start.set(start::Kind::Template, templates.iter().filter(|_| !only).map(|name| card(name, name, None)).collect());
    for (i, name) in templates.iter().enumerate() {
        sidebar.start.set_preview(start::Kind::Template, name, &drawing(petal, i + 4, 190.0));
    }
    let weak = Rc::downgrade(sidebar);
    sidebar.start.connect_choice(move |choice| {
        println!("{choice:?}");
        let Some(sidebar) = weak.upgrade() else { return };
        match choice {
            Choice::Discard(_) => sidebar.start.set(start::Kind::Recovery, vec![]),
            Choice::TemplatesFolder => {}
            _ => sidebar.set_starting(false),
        }
    });
}

fn fill_outline(sidebar: &Sidebar, petal: bool, names: &[&str; 4]) {
    let item = |label: &str, icon, level, kind| Item { id: format!("{level} {label}"), label: label.into(), icon, level, kind };
    let chart = Some(posy_ui::icons::CHART);
    if petal {
        sidebar.outline.set_kinds(&["Títulos", "Tablas", "Imágenes"]);
        sidebar.outline.set(vec![
            item("Introducción", None, 0, None),
            item(names[0], None, 1, Some(0)),
            item("En el jardín", None, 0, None),
            item(names[1], None, 1, Some(0)),
            item("Flores por estación", Some(icons::TABLE), 2, Some(1)),
            item("Lavanda", Some(icons::IMAGE), 2, Some(2)),
            item(names[2], None, 1, Some(0)),
            item(names[3], None, 1, Some(0)),
        ]);
    } else {
        sidebar.outline.set_kinds(&["Tablas", "Gráficos", "Nombres"]);
        sidebar.outline.set(vec![
            item(names[0], None, 0, None),
            item("TablaGastos", Some(icons::TABLE), 1, Some(0)),
            item("Gasto por mes", chart, 1, Some(1)),
            item("Presupuesto", Some("user-bookmarks-symbolic"), 1, Some(2)),
            item("Gastos_de_la_comunidad_sin_impuestos", Some("user-bookmarks-symbolic"), 1, Some(2)),
            item(names[1], None, 0, None),
            item("TablaPlantas", Some(icons::TABLE), 1, Some(0)),
            item(names[2], None, 0, None),
            item("Kilos por planta", chart, 1, Some(1)),
            item(names[3], None, 0, None),
        ]);
    }
    sidebar.outline.connect_activated(|id| println!("ir a {id}"));
    // Solo los nombres de celdas tienen menú.
    let root = sidebar.outline.root.downgrade();
    let named = |id: &str| id.ends_with("Presupuesto") || id.ends_with("impuestos");
    sidebar.outline.connect_menu(named, move |id, x, y| {
        let Some(root) = root.upgrade() else { return };
        println!("menú de {id}");
        let menu = gio::Menu::new();
        menu.append(Some("Editar…"), Some("nombre.editar"));
        menu.append(Some("Eliminar"), Some("nombre.eliminar"));
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        let actions = gio::SimpleActionGroup::new();
        actions.add_action_entries(["editar", "eliminar"].map(|name| gio::ActionEntry::builder(name).activate(move |_: &gio::SimpleActionGroup, _, _| println!("{name}")).build()));
        popover.insert_action_group("nombre", Some(&actions));
        popover.set_parent(&root);
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.connect_closed(|popover| {
            println!("menú cerrado");
            // La acción elegida llega después de cerrarse.
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        popover.popup();
    });
}

fn fill_review(sidebar: &Rc<Sidebar>, petal: bool, comparing: bool) {
    let kind = |name: &str, icon, none: &str, hint: &str| Kind { name: name.into(), icon, none: (none.into(), hint.into()) };
    let comments = kind("Comentarios", icons::COMMENT, "No hay comentarios", "Se añaden desde el menú ⋮ de la barra inferior");
    let error = "dialog-warning-symbolic";
    let changes = kind("Diferencias", "document-edit-symbolic", "Sin diferencias", "");
    sidebar.review.set_kinds(if petal {
        vec![comments, kind("Ortografía", "tools-check-spelling-symbolic", "No hay correcciones", ""), kind("Accesibilidad", error, "Sin avisos", ""), changes]
    } else {
        vec![comments, kind("Errores", error, "No hay celdas con error", ""), changes]
    });
    sidebar.review.set_can_compare(true);
    sidebar.review.set_can_comment(true);
    sidebar.review.set_can_ask(std::env::var("IA").is_ok());
    sidebar.review.set_comparison(comparing.then_some(if petal { "jardín-anterior.pptx" } else { "huerto-anterior.xlsx" }));
    if !petal {
        let partial = std::env::var("VISTA").is_ok_and(|v| v == "motivo");
        sidebar.review.set_comparison_note(Some(if partial {
            "Hay demasiadas diferencias: se ven las 2.000 primeras.\n\nNo se comparan formatos, comentarios, gráficos ni tablas dinámicas."
        } else {
            "Compara cada celda con la que está en su mismo sitio. Si has insertado filas o columnas, saldrán más diferencias."
        }));
    }
    let place = |a: &str, b: &str| if petal { a.to_string() } else { b.to_string() };
    let comment = Finding {
        id: "c1".into(),
        title: "Marta".into(),
        text: place("¿Ponemos aquí la foto del romero?", "¿Está incluido el abono de marzo?"),
        detail: place("Diapositiva 2", "Gastos, C5"),
        date: "Ayer".into(),
        replies: vec![Reply { author: "Luis".into(), date: "Hoy".into(), text: "Sí, la añado.".into(), own: true }],
        can_reply: true,
        more: vec![("resolve", "Resolver".into()), ("delete", "Eliminar".into())],
        ..Default::default()
    };
    let list = if comparing {
        let change = |id: &str, title: &str, text: &str, detail: String, back: &str| Finding {
            id: id.into(),
            kind: if petal { 3 } else { 2 },
            title: title.into(),
            text: text.into(),
            detail,
            actions: vec![("accept", back.into()), ("reject", "Conservar".into())],
            ..Default::default()
        };
        let mut list = vec![
            change("d1", "Cambiado", &place("El título era «Plantar para abejas»", "Era 120 y ahora es 135"), place("Diapositiva 2", "Gastos, B4"), "Recuperar"),
            change("d2", "Añadido", &place("No estaba en la versión anterior", "La hoja no estaba en la versión anterior"), place("Diapositiva 4", "Riego"), "Quitar"),
        ];
        if std::env::var("VISTA").is_ok_and(|v| v == "motivo") {
            list[0].problem = place("No se puede recuperar: el diseño ya no existe", "No se puede recuperar: la celda está bloqueada");
        }
        list
    } else if petal {
        vec![
            comment,
            Finding {
                id: "o1".into(),
                kind: 1,
                title: "abejorro5".into(),
                text: "Puede tener una falta".into(),
                detail: "Sugerencia: abejorros".into(),
                actions: vec![("apply", "Aplicar".into()), ("ignore", "Ignorar".into())],
                more: vec![("other", "Cambiar por «abejorro»".into()), ("all", "Ignorar todas".into())],
                ..Default::default()
            },
            Finding {
                id: "a1".into(),
                kind: 2,
                title: "Imagen sin descripción".into(),
                detail: "Diapositiva 3".into(),
                actions: vec![("describe", "Describir…".into())],
                ..Default::default()
            },
        ]
    } else {
        vec![
            comment,
            Finding {
                id: "n1".into(),
                title: "Nota".into(),
                text: "El precio es por saco, no por kilo.".into(),
                detail: "Gastos, B7".into(),
                opens: true,
                more: vec![("edit", "Editar nota…".into()), ("delete", "Eliminar".into())],
                ..Default::default()
            },
            Finding { id: "e1".into(), kind: 1, title: "#¡DIV/0!".into(), text: "La fórmula divide entre cero".into(), detail: "Cosecha, D7".into(), ..Default::default() },
            Finding { id: "e2".into(), kind: 1, title: "#¿NOMBRE?".into(), text: "No existe el nombre «Presupuest»".into(), detail: "Gastos, E2".into(), ..Default::default() },
        ]
    };
    sidebar.review.set_all(if comparing { &[("accept", "Recuperar todo"), ("reject", "Conservar todo")] } else { &[] });
    sidebar.review.set(list.clone());
    let (weak, list) = (Rc::downgrade(sidebar), std::cell::RefCell::new(list));
    sidebar.review.connect_act(move |act| {
        println!("{act:?}");
        let Some(sidebar) = weak.upgrade() else { return };
        let mut findings = list.borrow_mut();
        match act {
            Act::Go(_) | Act::Open(_) => return,
            Act::Comment => {
                drop(findings);
                return if petal { sidebar.review.compose("Agua y refugio", "Diapositiva 3", "") } else { sidebar.review.compose("Gastos, C5", "", "") };
            }
            Act::New(text) => {
                let id = format!("nuevo{}", findings.len());
                findings.insert(
                    0,
                    Finding {
                        id: id.clone(),
                        title: "Tú".into(),
                        text,
                        own: true,
                        can_reply: true,
                        date: "Ahora".into(),
                        more: vec![("resolve", "Resolver".into()), ("delete", "Eliminar".into())],
                        ..Default::default()
                    },
                );
                let all = findings.clone();
                drop(findings);
                sidebar.review.set(all);
                sidebar.reveal(&id);
                return;
            }
            Act::Ask => {
                drop(findings);
                return if petal { sidebar.review.ask("Agua y refugio", "Diapositiva 3", "") } else { sidebar.review.ask("Gastos", "", "") };
            }
            Act::Question(said) => {
                findings.insert(0, Finding { id: "ia".into(), title: "Asistente".into(), text: said.clone(), page: true, ..Default::default() });
                let all = findings.clone();
                drop(findings);
                sidebar.review.set(all);
                return talk(&sidebar, petal, &said);
            }
            Act::Compare | Act::EndComparison => {
                drop(findings);
                return fill_review(&sidebar, petal, act == Act::Compare);
            }
            Act::Reply(id, text) => {
                if let Some(f) = findings.iter_mut().find(|f| f.id == id) {
                    f.replies.push(Reply { author: "Tú".into(), date: "Ahora".into(), text, own: true });
                }
            }
            Act::Do(id, what @ ("resolve" | "reopen")) => findings.iter_mut().filter(|f| f.id == id).for_each(|f| f.resolved = what == "resolve"),
            Act::All(_) => {
                findings.retain(|f| !f.problem.is_empty());
                if findings.is_empty() {
                    sidebar.review.set_all(&[]);
                }
            }
            Act::Do(id, _) => findings.retain(|f| f.id != id),
        }
        sidebar.review.set(findings.clone());
    });
}

/// La conversación que empieza una pregunta.
fn talk(sidebar: &Rc<Sidebar>, petal: bool, said: &str) {
    let head = Header::new();
    if petal {
        head.set("Agua y refugio", "Diapositiva 3")
    } else {
        head.set("Gastos, C5", "")
    }
    let weak = Rc::downgrade(sidebar);
    head.back.connect_clicked(move |_| {
        if let Some(sidebar) = weak.upgrade() {
            sidebar.review.close_page();
        }
    });
    let chat = Rc::new(Assistant::new(&[]));
    chat.set_hint("Pregunta o pide cambios");
    chat.say(said);
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.append(&head.root);
    page.append(&chat.root);
    sidebar.review.show_page("ia", &page);
    chat.focus();
    // En una app vive con la ventana.
    std::mem::forget(chat);
}

/// Una hoja o una diapositiva inventada. La 9 está en blanco.
fn drawing(petal: bool, which: usize, width: f64) -> gdk::Paintable {
    let (w, h) = (900.0, if petal { 506.0 } else { 560.0 });
    let scale = width / w;
    let snapshot = gtk::Snapshot::new();
    let cr = snapshot.append_cairo(&graphene::Rect::new(0.0, 0.0, width as f32, (h * scale) as f32));
    cr.scale(scale, scale);
    let color = |cr: &cairo::Context, hex: u32| {
        let part = |shift: u32| f64::from(hex >> shift & 255) / 255.0;
        cr.set_source_rgb(part(16), part(8), part(0));
    };
    let block = |hex: u32, x: f64, y: f64, w: f64, h: f64| {
        color(&cr, hex);
        cr.rectangle(x, y, w, h);
        let _ = cr.fill();
    };
    let write = |hex: u32, size: f64, x: f64, y: f64, text: &str| {
        color(&cr, hex);
        cr.select_font_face("Inter", cairo::FontSlant::Normal, if size > 24.0 { cairo::FontWeight::Bold } else { cairo::FontWeight::Normal });
        cr.set_font_size(size);
        cr.move_to(x, y);
        let _ = cr.show_text(text);
    };
    block(0xffffff, 0.0, 0.0, w, h);
    let tint = [0x26a269, 0xe66100, 0x1c71d8, 0x9141ac, 0xc64600, 0x2ec27e][which % 6];
    if petal {
        if which == 9 {
            write(0x9a9996, 44.0, 200.0, 220.0, "Pulsa para añadir un título");
            write(0x9a9996, 24.0, 300.0, 290.0, "Pulsa para añadir un subtítulo");
        } else {
            let titles = ["Un jardín para las abejas", "Qué plantar", "Agua y refugio", "Calendario", "Título de la clase", "Informe"];
            write(tint, 50.0, 60.0, 110.0, titles[which]);
            for (i, line) in ["Flores de marzo a octubre", "Nada de pesticidas", "Un rincón sin segar"].iter().enumerate() {
                write(0x3d3846, 24.0, 90.0, 200.0 + 60.0 * i as f64, line);
            }
            color(&cr, tint);
            cr.arc(700.0, 300.0, 110.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            block(0xf6d32d, 660.0, 260.0, 80.0, 80.0);
        }
    } else {
        for x in 0..7 {
            block(0xdeddda, 130.0 * f64::from(x), 0.0, 1.0, h);
        }
        for y in 0..15 {
            block(0xdeddda, 0.0, 40.0 * f64::from(y), w, 1.0);
        }
        if which != 9 {
            block(tint, 130.0, 40.0, 520.0, 40.0);
            for (i, head) in ["Mes", "Plantas", "Abono", "Total"].iter().enumerate() {
                write(0xffffff, 22.0, 142.0 + 130.0 * i as f64, 68.0, head);
            }
            for (i, month) in ["Enero", "Febrero", "Marzo", "Abril", "Mayo"].iter().enumerate() {
                let y = 108.0 + 40.0 * i as f64;
                write(0x3d3846, 22.0, 142.0, y, month);
                for (c, value) in [40 + 7 * i + which, 12 + 3 * i, 52 + 10 * i + which].iter().enumerate() {
                    write(0x3d3846, 22.0, 330.0 + 130.0 * c as f64, y, &value.to_string());
                }
                block(tint, 180.0 + 90.0 * i as f64, 500.0 - 35.0 * (i + 1) as f64, 60.0, 35.0 * (i + 1) as f64);
            }
        }
    }
    drop(cr);
    snapshot.to_paintable(None).unwrap()
}

/// Una página de texto, como las de Leaf.
fn sheet(which: usize) -> gdk::Paintable {
    let snapshot = gtk::Snapshot::new();
    let block = |color: u32, x: f32, y: f32, w: f32, h: f32| {
        let part = |shift: u32| f32::from((color >> shift) as u8) / 255.0;
        snapshot.append_color(&gdk::RGBA::new(part(16), part(8), part(0), 1.0), &gtk::graphene::Rect::new(x, y, w, h));
    };
    block(0xffffff, 0.0, 0.0, 210.0, 297.0);
    block(0x3d3846, 25.0, 30.0, 90.0 + 8.0 * which as f32, 8.0);
    for line in 0..18_u8 {
        block(0xc0bfbc, 25.0, 55.0 + 11.0 * f32::from(line), if line % 6 == 5 { 90.0 } else { 160.0 }, 4.0);
    }
    snapshot.to_paintable(None).unwrap()
}
