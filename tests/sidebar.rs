mod common;

use std::{cell::RefCell, rc::Rc};

use common::{button, find, settle};
use gtk::{gdk, glib, prelude::*};
use posy_ui::{
    Sidebar, View,
    outline::Item,
    review::{Act, Finding, Kind, Reply},
    start::{self, Card, Choice},
    thumbnails,
};

fn label(root: &gtk::Widget, text: &str) -> bool {
    find(root, &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text)).is_some()
}

fn tip(root: &impl IsA<gtk::Widget>, text: &str) -> gtk::Button {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::Button>() && w.tooltip_text().is_some_and(|t| t == text)).and_downcast().unwrap_or_else(|| panic!("falta «{text}»"))
}

fn dropdown(root: &impl IsA<gtk::Widget>, at: usize) -> gtk::DropDown {
    let count = std::cell::Cell::new(0);
    find(root.upcast_ref(), &|w| w.is_mapped() && w.is::<gtk::DropDown>() && count.replace(count.get() + 1) == at).and_downcast().unwrap()
}

fn log<T: 'static>() -> (Rc<RefCell<Vec<T>>>, impl Fn(T) + 'static) {
    let log = Rc::new(RefCell::new(vec![]));
    let put = log.clone();
    (log, move |value| put.borrow_mut().push(value))
}

#[test]
fn sidebar() {
    // Los textos, en inglés.
    unsafe { std::env::set_var("LANGUAGE", "en") };
    adw::init().unwrap();
    let sidebar = Sidebar::new("Sheets");
    let window = adw::Window::builder().default_width(240).default_height(700).content(&sidebar.root).build();
    let root: gtk::Widget = sidebar.root.clone().upcast();
    sidebar.set_pages(&gtk::Label::new(Some("miniaturas")));
    sidebar.set_add(&gtk::Button::with_label("New Sheet"));
    sidebar.set_search(&gtk::SearchEntry::new());
    let (views, run) = log();
    sidebar.connect_view(run);
    window.present();
    settle();
    frame(&sidebar, &root);
    assert_eq!(views.take(), [View::Start, View::Review, View::Start, View::Review, View::Search, View::Review, View::Pages, View::Outline, View::Search, View::Outline]);
    home(&sidebar, &root, &window);
    recent(&sidebar, &root);
    outline(&sidebar, &root);
    review(&sidebar, &root);
    reveal(&sidebar, &window);
    long(&sidebar, &window);
    title(&sidebar);
    pages_name(&sidebar, &root);
    whole(&sidebar, &root);
    begin(&sidebar, &root, &window);
}

/// Los botones tan anchos como el panel se leen enteros, también con el texto grande.
/// Comentar y preguntar se empiezan igual, y con algo abierto solo hay una barra.
fn begin(sidebar: &Sidebar, root: &gtk::Widget, window: &adw::Window) {
    let review = &sidebar.review;
    let bars = || {
        let count = std::cell::Cell::new(0);
        find(root, &|w| {
            count.set(count.get() + usize::from(w.is_mapped() && w.is::<adw::HeaderBar>()));
            false
        });
        (count.get(), sidebar.header.is_mapped())
    };
    let named = |name: &str| find(root, &|w| w.is_mapped() && w.is::<gtk::Button>() && label(w, name)).and_downcast::<gtk::Button>();
    let focused = || gtk::prelude::GtkWindowExt::focus(window).unwrap();
    let (acts, run) = log();
    review.connect_act(run);
    review.set(vec![]);
    review.set_can_compare(false);
    sidebar.show(View::Review);
    settle();
    assert!(named("Comment").is_none() && named("Ask").is_none());
    review.set_can_comment(true);
    settle();
    assert!(named("Ask").is_none() && named("Comment").unwrap().width() > 200, "solo, a todo el ancho");
    review.set_can_ask(true);
    settle();
    assert!((named("Comment").unwrap().width() - named("Ask").unwrap().width()).abs() <= 1 && bars() == (1, true));
    for name in ["Comment", "Ask"] {
        let label = find(named(name).unwrap().upcast_ref(), &|w| w.is::<gtk::Label>()).and_downcast::<gtk::Label>().unwrap();
        assert!(label.layout().line_count() == 1 && !label.layout().is_ellipsized(), "{name}");
    }
    named("Comment").unwrap().emit_clicked();
    assert_eq!(acts.take(), [Act::Comment]);
    review.compose("“gloves”", "Page 1", "");
    settle();
    assert_eq!(bars(), (1, false));
    assert!(label(root, "“gloves”") && label(root, "Page 1") && named("Comment").is_none());
    let field = focused().downcast::<gtk::TextView>().unwrap();
    // A medias, se queda para luego; con otra vista delante vuelve la barra del panel.
    field.buffer().set_text("Who?");
    sidebar.show(View::Pages);
    settle();
    assert_eq!(bars(), (1, true));
    sidebar.show(View::Review);
    settle();
    assert_eq!(bars(), (1, false));
    tip(root, "Back").emit_clicked();
    settle();
    assert_eq!((bars(), Some(focused())), ((1, true), named("Comment").map(|b| b.upcast())));
    review.set(vec![]);
    review.compose("“boots”", "", "");
    settle();
    assert_eq!(field.buffer().text(&field.buffer().start_iter(), &field.buffer().end_iter(), false), "Who?");
    tip(root, "Send").emit_clicked();
    assert_eq!(acts.take(), [Act::New("Who?".into())]);
    settle();
    assert_eq!(bars(), (1, true));
    // El asistente, igual, con la página de la app.
    let page = gtk::Box::default();
    let head = posy_ui::thread::Header::new();
    page.append(&head.root);
    review.ask("Workbook", "", "");
    settle();
    assert!(bars() == (1, false) && label(root, "Workbook") && field.buffer().char_count() == 0);
    field.buffer().set_text("Why?");
    tip(root, "Back").emit_clicked();
    settle();
    assert_eq!(Some(focused()), named("Ask").map(|b| b.upcast()));
    review.ask("Workbook", "", "");
    settle();
    tip(root, "Send").emit_clicked();
    assert_eq!(acts.take(), [Act::Question("Why?".into())]);
    review.show_page("a", &page);
    settle();
    assert_eq!((bars(), named("Ask").is_some()), ((1, false), false));
    review.set(vec![Finding { id: "a".into(), title: "Assistant".into(), page: true, ..Default::default() }]);
    review.close_page();
    settle();
    assert_eq!(bars(), (1, true));
    assert!(sidebar.reveal("a"));
    assert_eq!(acts.take(), [Act::Open("a".into())]);
    review.show_page("a", &page);
    settle();
    assert_eq!(bars(), (1, false));
    // En Mac el texto citado no cabe en la barra: va debajo, entero.
    let settings = gtk::Settings::default().unwrap();
    let before = settings.gtk_decoration_layout();
    head.set("“A long quote”", "Page 1");
    for (layout, below) in [("close,minimize,maximize:", true), (":close", false)] {
        settings.set_gtk_decoration_layout(Some(layout));
        settle();
        assert!(head.go.is_mapped() && head.go.ancestor(adw::HeaderBar::static_type()).is_none() == (below || cfg!(target_os = "macos")), "{layout}");
    }
    settings.set_gtk_decoration_layout(before.as_deref());
}

fn whole(sidebar: &Sidebar, root: &gtk::Widget) {
    let settings = gtk::Settings::default().unwrap();
    let before = settings.gtk_xft_dpi();
    sidebar.review.set_comparison(None);
    sidebar.review.set_can_compare(true);
    sidebar.review.set_all(&[("accept", "Restore Every Difference"), ("reject", "Keep All")]);
    for scale in [1.0, 1.5] {
        settings.set_gtk_xft_dpi((96.0 * 1024.0 * scale) as i32);
        for (view, texts) in [(View::Review, ["Compare with an Earlier Version…", "Restore Every Difference"].as_slice()), (View::Start, &["Open Templates Folder"])] {
            sidebar.show(view);
            settle();
            for text in texts {
                let label = find(button(root, text).unwrap().upcast_ref(), &|w| w.is::<gtk::Label>()).and_downcast::<gtk::Label>().unwrap();
                assert!(!label.layout().is_ellipsized() && label.layout().pixel_size().0 <= label.width(), "{text}, {scale}");
            }
            // Con dos líneas, la barra de abajo crece: las pestañas no se salen del panel.
            let last = if view == View::Start { button(root, texts[0]).unwrap() } else { tip(root, "Review") };
            let place = last.compute_bounds(root).unwrap();
            assert!(place.y() + place.height() + 6.0 <= root.height() as f32, "{view:?}, {scale}");
        }
    }
    settings.set_gtk_xft_dpi(before);
    sidebar.review.set_all(&[]);
}

/// Cambiar el nombre de las miniaturas no cambia de vista, ni en ellas ni en Estructura.
fn pages_name(sidebar: &Sidebar, root: &gtk::Widget) {
    for view in [View::Pages, View::Outline] {
        sidebar.show(view);
        settle();
        let (views, run) = log();
        sidebar.connect_view(run);
        for name in ["Layouts", "Sheets"] {
            sidebar.set_pages_name(name);
            settle();
            assert_eq!((sidebar.view(), views.borrow().len()), (view, 0));
            let choice = find(root, &|w| w.is::<gtk::DropDown>() && w.is_mapped()).and_downcast::<gtk::DropDown>().unwrap();
            let chosen = choice.selected_item().and_downcast::<gtk::StringObject>().unwrap();
            assert_eq!(chosen.string(), if view == View::Pages { name } else { "Structure" });
            assert_eq!(choice.model().unwrap().item(0).and_downcast::<gtk::StringObject>().unwrap().string(), name);
        }
    }
}

/// Una lista larga se llena poco a poco, y lo que no cambia sigue siendo la misma tarjeta.
/// El título se quita si los botones de la ventana van a la izquierda, como en Mac, y vuelve si no.
fn title(sidebar: &Sidebar) {
    let settings = gtk::Settings::default().unwrap();
    let before = settings.gtk_decoration_layout();
    let title = sidebar.header.title_widget().unwrap();
    for (layout, shown) in [("close,minimize,maximize:", false), (":minimize,maximize,close", true), ("close:", false), ("menu:close", true)] {
        settings.set_gtk_decoration_layout(Some(layout));
        settle();
        assert_eq!(title.is_mapped(), shown && !cfg!(target_os = "macos"), "{layout}");
    }
    settings.set_gtk_decoration_layout(before.as_deref());
    settle();
}

fn long(sidebar: &Sidebar, window: &adw::Window) {
    let finding = |i: usize| Finding { id: format!("n{i}"), title: format!("Aviso {i}"), actions: vec![("fix", "Fix".into())], ..Default::default() };
    let cards = || {
        let first = find(sidebar.review.root.upcast_ref(), &|w| w.has_css_class("posy-finding")).unwrap();
        std::iter::successors(Some(first), |w| w.next_sibling()).collect::<Vec<_>>()
    };
    let scroll = sidebar.review.root.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
    let place = || scroll.vadjustment().value();
    let wait = |count: usize| {
        (0..30).any(|_| {
            settle();
            cards().len() == count
        })
    };
    let mut list: Vec<_> = (0..300).map(finding).collect();
    sidebar.review.set_filter(None);
    sidebar.review.set(list.clone());
    assert!(cards().len() < 40, "no se ponen todas de golpe");
    assert!(sidebar.reveal("n250"));
    assert!(wait(300));
    settle();
    let focused = || gtk::prelude::GtkWindowExt::focus(window).and_then(|w| w.ancestor(gtk::Box::static_type()));
    assert_eq!(focused().as_ref(), cards().get(250), "espera a que esté su tarjeta");
    // Cambia una que no se ve y se quita otra de más abajo.
    let (before, at) = (cards(), place());
    list[10].title = "Otro".into();
    list.remove(280);
    sidebar.review.set(list.clone());
    settle();
    let after = cards();
    assert_eq!(after.len(), 299);
    assert!(after.iter().enumerate().all(|(i, card)| (i == 10) != (*card == before[i + usize::from(i >= 280)])));
    assert_eq!((focused().as_ref(), place()), (after.get(250), at));
    // Cambian todas: la del foco, al momento, y las demás en su sitio.
    list.iter_mut().for_each(|f| f.text = "Texto".into());
    sidebar.review.set(list.clone());
    assert_eq!(cards().len(), 299);
    assert_eq!(focused().as_ref(), cards().get(250));
    settle();
    settle();
    // Se quita la que tiene el foco: pasa a la siguiente.
    list.remove(250);
    sidebar.review.set(list.clone());
    settle();
    assert_eq!((focused().as_ref(), cards().len()), (cards().get(250), 298));
}

fn reveal(sidebar: &Sidebar, window: &adw::Window) {
    let finding = |i: usize| Finding { id: format!("f{i}"), kind: i % 2, title: format!("Hallazgo {i}"), text: "Texto".into(), ..Default::default() };
    let list: Vec<_> = (0..40).map(finding).collect();
    let card = || {
        gtk::prelude::GtkWindowExt::focus(window)
            .and_then(|w| w.ancestor(gtk::Box::static_type()))
            .and_then(|card| find(&card, &|w| w.has_css_class("heading")))
            .and_downcast::<gtk::Label>()
            .map(|title| title.label().replace("Hallazgo ", "f"))
    };
    let top = |sidebar: &Sidebar| {
        let scroll = sidebar.review.root.ancestor(gtk::ScrolledWindow::static_type()).unwrap();
        let card = find(sidebar.review.root.upcast_ref(), &|w| w.focus_child().is_some() && w.has_css_class("posy-finding")).unwrap();
        card.compute_bounds(&scroll).unwrap().y()
    };
    sidebar.review.set_filter(None);
    sidebar.review.set(list.clone());
    sidebar.set_searching(true);
    settle();
    assert!(sidebar.reveal("f20"));
    settle();
    assert_eq!((sidebar.view(), card().as_deref()), (View::Review, Some("f20")));
    assert!(top(sidebar).abs() < 1.0, "la tarjeta queda arriba");
    // El filtro cambia solo si la esconde, y la lista se rehace justo después.
    sidebar.review.set_filter(Some(1));
    settle();
    assert!(sidebar.reveal("f21") && sidebar.reveal("f8"));
    sidebar.review.set(list[2..].to_vec());
    settle();
    assert_eq!(card().as_deref(), Some("f8"));
    assert!(top(sidebar).abs() < 1.0);
    assert!(!sidebar.reveal("otro"));
}

fn frame(sidebar: &Sidebar, root: &gtk::Widget) {
    assert!(label(root, "miniaturas") && label(root, "New Sheet"));
    sidebar.set_starting(true);
    settle();
    assert!(label(root, "Open Templates Folder") && !label(root, "New Sheet"));
    sidebar.show(View::Review);
    sidebar.set_starting(true);
    sidebar.set_starting(false);
    assert_eq!(sidebar.view(), View::Review, "al salir de Inicio vuelve lo de antes");
    sidebar.set_searching(true);
    settle();
    tip(root, "Review").emit_clicked();
    assert_eq!(sidebar.view(), View::Review, "la pestaña puesta también cierra la búsqueda");
    tip(root, "Navigation").emit_clicked();
    settle();
    dropdown(root, 0).set_selected(1);
    settle();
    assert_eq!(sidebar.view(), View::Outline);
    sidebar.set_searching(true);
    sidebar.set_searching(false);
    assert_eq!(sidebar.view(), View::Outline);
}

fn home(sidebar: &Sidebar, root: &gtk::Widget, window: &adw::Window) {
    use adw::prelude::*;
    let (choices, run) = log();
    sidebar.start.connect_choice(run);
    let card = |id: &str, name: &str| Card { id: id.into(), name: name.into(), detail: None };
    sidebar.start.set(start::Kind::Recovery, vec![card("7", "Notes")]);
    sidebar.start.set(start::Kind::Template, vec![card("/t/a.xltx", "Budget")]);
    sidebar.set_starting(true);
    settle();
    // Una miniatura grande no ensancha el panel.
    let image = gtk::gdk::Paintable::new_empty(2000, 1000);
    sidebar.start.set_preview(start::Kind::Template, "/t/a.xltx", &image);
    settle();
    assert!(root.measure(gtk::Orientation::Horizontal, -1).0 <= 240);
    // El candado se queda al cambiar la lista y se va cuando hay miniatura.
    let locks = || find(root, &|w| w.has_css_class("posy-lock") && w.is_mapped()).is_some();
    assert!(!locks());
    sidebar.start.set_locked(start::Kind::Recovery, "7");
    sidebar.start.set(start::Kind::Recovery, vec![card("8", "Other"), card("7", "Notes")]);
    settle();
    assert!(locks());
    sidebar.start.set_preview(start::Kind::Recovery, "7", &image);
    sidebar.start.set(start::Kind::Recovery, vec![card("7", "Notes")]);
    settle();
    assert!(!locks());
    tip(root, "Notes").emit_clicked();
    tip(root, "Budget").emit_clicked();
    tip(root, "Open Templates Folder").emit_clicked();
    assert_eq!(choices.take(), [Choice::Recover("7".into()), Choice::Template("/t/a.xltx".into()), Choice::TemplatesFolder]);
    for (response, expected) in [("cancel", vec![]), ("discard", vec![Choice::Discard("7".into())])] {
        tip(root, "Discard recovery of “Notes”").emit_clicked();
        settle();
        let dialog: adw::AlertDialog = window.visible_dialog().and_downcast().unwrap();
        let text = dialog.response_label(response);
        find(dialog.upcast_ref(), &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.is_mapped() && b.label().is_some_and(|l| l == text)))
            .and_downcast::<gtk::Button>()
            .unwrap()
            .emit_clicked();
        settle();
        assert_eq!(choices.take(), expected);
    }
}

/// El historial con sus miniaturas, y los títulos de los demás grupos, que salen con él.
fn recent(sidebar: &Sidebar, root: &gtk::Widget) {
    const APP: &str = "Posy-prueba";
    let folder = std::env::temp_dir().join(format!("posy-recent-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (choices, run) = log();
    sidebar.start.connect_choice(run);
    sidebar.start.set(start::Kind::Recovery, vec![]);
    sidebar.start.set(start::Kind::Template, vec![]);
    sidebar.set_starting(true);
    let wait = || (0..3).for_each(|_| settle());
    sidebar.start.show_recent(APP);
    wait();
    assert!(!label(root, "History"));

    let image = gdk::MemoryTexture::new(20, 10, gdk::MemoryFormat::R8g8b8, &glib::Bytes::from_owned(vec![200; 600]), 60);
    let manager = gtk::RecentManager::default();
    let uris = ["imagen <b> & {a}.xlsx", "contraseña.xlsx", "nada.xlsx"].map(|name| {
        let path = folder.join(name);
        std::fs::write(&path, "x").unwrap();
        let uri = gtk::gio::File::for_path(&path).uri();
        assert!(manager.add_full(&uri, &gtk::RecentData::new(None, None, "text/plain", APP, "prueba %u", &[], false)));
        uri
    });
    thumbnails::keep(APP, &uris[0], Some(image.upcast_ref()));
    thumbnails::keep(APP, &uris[1], Some(image.upcast_ref()));
    wait();
    thumbnails::keep(APP, &uris[1], None);
    wait();
    sidebar.start.show_recent(APP);
    wait();
    assert!(label(root, "History") && !label(root, "Templates"));
    assert!(label(root, "imagen <b> & {a}.xlsx") && label(root, &folder.file_name().unwrap().to_string_lossy()));
    let picture = |uri: &str| {
        let name = gtk::gio::File::for_uri(uri).basename().unwrap().to_string_lossy().into_owned();
        let button = find(root, &|w| w.is::<gtk::Button>() && w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with(&name))).unwrap();
        let picture: gtk::Picture = find(&button, &|w| w.is::<gtk::Picture>()).and_downcast().unwrap();
        let icon: Option<gtk::Image> = find(&button, &|w| w.is::<gtk::Image>() && w.is_mapped()).and_downcast();
        (button, picture.paintable(), icon)
    };
    let (_, shown, icon) = picture(&uris[0]);
    let shown = shown.expect("tiene miniatura");
    assert_eq!((shown.intrinsic_width(), shown.intrinsic_height(), icon), (336, 168, None));
    let lock = |icon: Option<gtk::Image>| icon.expect("sale un icono").icon_name().as_deref() == Some("system-lock-screen-symbolic");
    let (_, shown, icon) = picture(&uris[1]);
    assert!(shown.is_none() && lock(icon), "con contraseña no se enseña la de antes");
    let (_, shown, icon) = picture(&uris[2]);
    assert!(shown.is_none() && !lock(icon));

    sidebar.start.set(start::Kind::Template, vec![Card { id: "t".into(), name: "Budget".into(), detail: None }]);
    settle();
    assert!(label(root, "Templates") && !label(root, "Recoverable"));
    picture(&uris[0]).0.downcast::<gtk::Button>().unwrap().emit_clicked();
    assert_eq!(choices.take(), [Choice::Open(uris[0].to_string())]);

    // «Borrar recientes» borra también las miniaturas.
    let images = glib::user_cache_dir().join("posy-prueba/recent");
    assert_eq!(std::fs::read_dir(&images).unwrap().count(), 2);
    uris.iter().for_each(|uri| manager.remove_item(uri).unwrap());
    thumbnails::clean(APP);
    assert_eq!(std::fs::read_dir(&images).unwrap().count(), 0);
    sidebar.start.show_recent(APP);
    settle();
    assert!(!label(root, "History") && !label(root, "Templates") && label(root, "Budget"), "como antes de haber historial");
    sidebar.start.set(start::Kind::Template, vec![]);
    sidebar.set_starting(false);
    settle();
    std::fs::remove_dir_all(&folder).unwrap();
}

fn outline(sidebar: &Sidebar, root: &gtk::Widget) {
    let item = |id: &str, level, kind| Item { id: id.into(), label: id.into(), icon: None, level, kind };
    sidebar.show(View::Outline);
    settle();
    assert!(label(root, "Nothing to Show"));
    sidebar.outline.set_kinds(&["Tables", "Charts"]);
    sidebar.outline.set(vec![item("One", 0, None), item("table", 1, Some(0)), item("chart", 1, Some(1)), item("Two", 0, None)]);
    let (gone, run) = log();
    sidebar.outline.connect_activated(move |id| run(id.to_string()));
    settle();
    let shown = |names: [bool; 4]| assert_eq!(["One", "table", "chart", "Two"].map(|name| label(root, name)), names);
    shown([true; 4]);
    tip(root, "Collapse “One”").emit_clicked();
    settle();
    shown([true, false, false, true]);
    tip(root, "Expand “One”").emit_clicked();
    dropdown(root, 1).set_selected(2);
    settle();
    shown([true, false, true, false]);
    sidebar.outline.select(Some("chart"));
    let list: gtk::ListBox = find(root, &|w| w.is_mapped() && w.is::<gtk::ListBox>()).and_downcast().unwrap();
    let row = list.selected_row().unwrap();
    assert_eq!(row.index(), 1);
    row.emit_activate();
    list.emit_by_name::<()>("row-activated", &[&row]);
    assert_eq!(gone.borrow().last().unwrap(), "chart");
    let (menus, run) = log();
    let menu = gtk::Popover::builder().child(&gtk::Button::with_label("Delete")).build();
    menu.set_parent(&sidebar.outline.root);
    let popover = menu.clone();
    sidebar.outline.connect_menu(
        |id| id == "chart",
        move |id, x, y| {
            assert!(x > 0.0 && y > 0.0, "el menú sale donde está la fila");
            run(id.to_string());
            popover.popup();
        },
    );
    settle();
    // Con el menú, las filas son nuevas. Solo lleva botón la que lo tiene.
    let row = list.selected_row().unwrap();
    let more = |name: &str| find(root, &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == format!("Actions for “{name}”")));
    assert!(more("chart").is_some() && ["One", "table", "Two"].iter().all(|name| more(name).is_none()));
    let keys = list.observe_controllers();
    let keys: gtk::EventControllerKey = (0..keys.n_items()).rev().find_map(|i| keys.item(i).and_downcast()).unwrap();
    row.grab_focus();
    let press = |key: gtk::gdk::Key| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(key), &0u32, &gtk::gdk::ModifierType::empty()]);
    assert!(!press(gtk::gdk::Key::a) && menus.borrow().is_empty());
    assert!(press(gtk::gdk::Key::Menu));
    assert_eq!(menus.borrow().last().unwrap(), "chart");
    settle();
    let focus = || row.root().and_then(|window| window.focus()).unwrap();
    assert!(focus().is_ancestor(&menu));
    menu.popdown();
    settle();
    assert_eq!(focus(), row, "al cerrarlo se sigue en la fila");
    menus.take();
    more("chart").and_downcast::<gtk::Button>().unwrap().emit_clicked();
    assert_eq!(menus.take(), ["chart"]);
    let tip = || more("chart").unwrap().has_tooltip();
    assert!(!tip(), "el rótulo taparía el menú");
    menu.popdown();
    settle();
    assert!(tip());
    list.row_at_index(0).unwrap().grab_focus();
    assert!(!press(gtk::gdk::Key::Menu) && menus.borrow().is_empty(), "sin menú, la tecla no hace nada");
    menu.unparent();
}

fn review(sidebar: &Sidebar, root: &gtk::Widget) {
    let kind = |name: &str, none: &str| Kind { name: name.into(), icon: "dialog-warning-symbolic", none: (none.into(), String::new()) };
    sidebar.review.set_kinds(vec![kind("Comments", "No Comments"), kind("Errors", "No Errors")]);
    sidebar.show(View::Review);
    settle();
    assert!(label(root, "Nothing to Review") && !label(root, "Compare with an Earlier Version…"));
    let (acts, run) = log();
    sidebar.review.connect_act(run);
    sidebar.review.set_can_compare(true);
    let comment = Finding { id: "c".into(), title: "Ana".into(), actions: vec![("fix", "Fix".into())], ..Default::default() };
    sidebar.review.set(vec![comment.clone()]);
    settle();
    tip(root, "Go to This Place").emit_clicked();
    button(root, "Fix").unwrap().emit_clicked();
    tip(root, "Compare with an Earlier Version…").emit_clicked();
    assert_eq!(acts.take(), [Act::Go("c".into()), Act::Do("c".into(), "fix"), Act::Compare]);
    sidebar.review.set_comparison(Some("old"));
    settle();
    assert!(label(root, "Compared with “old”"));
    sidebar.review.set(vec![Finding { problem: "Locked cell".into(), ..comment.clone() }]);
    settle();
    assert!(label(root, "Locked cell") && button(root, "Fix").is_some());
    sidebar.review.set(vec![comment.clone()]);
    acts.take();
    sidebar.review.set_all(&[("accept", "Restore All"), ("reject", "Keep All")]);
    button(root, "Restore All").unwrap().emit_clicked();
    assert_eq!(acts.take(), [Act::All("accept")]);
    sidebar.review.set_all(&[]);
    assert!(button(root, "Restore All").is_none());
    sidebar.review.set_comparison_note(Some("By position"));
    assert!(label(root, "By position"));
    sidebar.review.set_comparison(None);
    assert!(!label(root, "By position"));
    sidebar.review.set_comparison(Some("old"));
    settle();
    tip(root, "End Comparison").emit_clicked();
    assert_eq!(acts.take(), [Act::EndComparison]);

    // Las opciones de una tarjeta, una debajo de otra y enteras en el panel más estrecho.
    let word = Finding {
        id: "w".into(),
        title: "abejorro5".into(),
        actions: vec![("apply", "Aplicar".into()), ("ignore", "Ignorar".into())],
        more: vec![("all", "Ignorar todas".into())],
        ..Default::default()
    };
    sidebar.review.set(vec![word, comment.clone()]);
    settle();
    let (apply, ignore, go) = (button(root, "Aplicar").unwrap(), button(root, "Ignorar").unwrap(), tip(root, "Go to This Place"));
    let place = |w: &gtk::Button| w.compute_bounds(root).unwrap();
    assert_eq!(place(&apply).x(), place(&ignore).x());
    assert!(place(&apply).y() + place(&apply).height() <= place(&ignore).y() && place(&go).y() < place(&apply).y());
    sidebar.review.set(vec![comment.clone()]);
    settle();

    opened(sidebar, root);
    sidebar.review.connect_act(|_| {});

    sidebar.review.set(vec![comment]);
    sidebar.review.set_filter(Some(1));
    settle();
    assert!(label(root, "No Errors") && !label(root, "Ana"));

    // El filtro sigue si solo cambian los textos de un tipo, y `show_kind` no lo cierra si se ve todo.
    sidebar.review.set(vec![]);
    sidebar.review.set_filter(Some(1));
    sidebar.review.set_kinds(vec![kind("Comments", "No Comments"), kind("Errors", "Checking…")]);
    settle();
    assert!(label(root, "Checking…"));
    sidebar.review.show_kind(0);
    settle();
    assert!(label(root, "No Comments"));
    sidebar.review.set_filter(None);
    sidebar.review.show_kind(1);
    settle();
    assert!(label(root, "Nothing to Review"));
}

/// Un comentario se abre a todo el panel, y su respuesta a medias lo espera.
fn opened(sidebar: &Sidebar, root: &gtk::Widget) {
    let (acts, run) = log();
    sidebar.review.connect_act(run);
    let reply = |text: &str| Reply { author: "Luis".into(), text: text.into(), ..Default::default() };
    let comment = Finding {
        id: "a".into(),
        title: "Ana".into(),
        text: "Seeds?".into(),
        detail: "Sheet1, B2".into(),
        can_reply: true,
        replies: vec![reply("No"), reply("Maybe")],
        more: vec![("resolve", "Resolve".into()), ("delete", "Delete".into())],
        ..Default::default()
    };
    let note = Finding { id: "b".into(), title: "Note".into(), text: "Per bag".into(), opens: true, more: vec![("edit", "Edit".into())], ..Default::default() };
    sidebar.review.set(vec![comment.clone(), note.clone()]);
    settle();
    let card = |title: &str| {
        let title = find(root, &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == title)).unwrap();
        title.ancestor(gtk::Button::static_type()).and_downcast::<gtk::Button>().unwrap()
    };
    let field = || find(root, &|w| w.is_mapped() && w.is::<gtk::TextView>()).and_downcast::<gtk::TextView>();
    let said = || field().map(|view| view.buffer()).map(|b| b.text(&b.start_iter(), &b.end_iter(), true).to_string());
    assert!(label(root, "2 replies") && !label(root, "Maybe") && field().is_none());
    card("Ana").emit_clicked();
    settle();
    assert_eq!(acts.take(), [Act::Go("a".into())]);
    assert!(label(root, "Maybe") && label(root, "Sheet1, B2") && !label(root, "Note") && !label(root, "End Comparison"));
    assert!(field().unwrap().has_focus());
    // El foco sigue en la misma respuesta aunque cambien las fechas, se quite otra de antes o haya dos iguales.
    let bubble = |text: &str| {
        find(root, &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text)).unwrap().ancestor(posy_ui::thread::Bubble::static_type()).unwrap()
    };
    let with = |date: &str, texts: &[&str]| {
        let replies = texts.iter().map(|text| Reply { date: date.into(), ..reply(text) }).collect();
        sidebar.review.set(vec![Finding { replies, ..comment.clone() }, note.clone()]);
        settle();
    };
    bubble("No").grab_focus();
    with("1 min", &["No", "Maybe"]);
    assert!(bubble("No").has_focus(), "el foco se va con la fecha");
    with("2 min", &["No", "Maybe", "No"]);
    bubble("No").next_sibling().and_then(|w| w.next_sibling()).unwrap().grab_focus();
    with("3 min", &["No", "Maybe", "No"]);
    assert!(!bubble("No").has_focus() && bubble("Maybe").next_sibling().unwrap().has_focus(), "salta a la otra igual");
    bubble("Maybe").grab_focus();
    with("3 min", &["Maybe", "No"]);
    assert!(bubble("Maybe").has_focus(), "el foco no sigue a la respuesta");
    with("3 min", &["No"]);
    assert!(field().unwrap().has_focus());
    // Llega otro hallazgo mientras se escribe, y se vuelve sin enviar.
    field().unwrap().buffer().set_text(" Yes ");
    sidebar.review.set(vec![Finding { id: "e".into(), kind: 1, title: "Error".into(), ..Default::default() }, comment.clone(), note.clone()]);
    settle();
    assert_eq!(said().as_deref(), Some(" Yes "));
    tip(root, "Back").emit_clicked();
    settle();
    assert!(field().is_none() && card("Ana").has_focus(), "el foco vuelve a su tarjeta");
    // Una nota no lleva campo, ni nada que resolver.
    card("Note").emit_clicked();
    settle();
    let check = || find(root, &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == "Mark as Resolved" || t == "Reopen")).and_downcast::<gtk::ToggleButton>();
    assert!(label(root, "Per bag") && field().is_none() && check().is_none());
    // Desde el documento se pasa de uno a otro.
    assert!(sidebar.reveal("a"));
    settle();
    assert_eq!(said().as_deref(), Some("Yes"));
    acts.take();
    tip(root, "Send").emit_clicked();
    check().unwrap().set_active(true);
    assert_eq!(acts.take(), [Act::Reply("a".into(), "Yes".into()), Act::Do("a".into(), "resolve")]);
    assert_eq!(said().as_deref(), Some(""));
    sidebar.review.set(vec![Finding { resolved: true, more: vec![("reopen", "Reopen".into())], ..comment.clone() }, note.clone()]);
    settle();
    check().unwrap().set_active(false);
    assert_eq!(acts.take(), [Act::Do("a".into(), "reopen")]);
    // Si se elimina, vuelve la lista.
    sidebar.review.set(vec![note.clone()]);
    settle();
    assert!(label(root, "Note") && label(root, "End Comparison") && field().is_none());
    // Lo que pide la app se ve aunque haya uno abierto.
    card("Note").emit_clicked();
    settle();
    sidebar.review.show_kind(1);
    settle();
    assert!(label(root, "Note") && !tip_seen(root, "Back"));
}

fn tip_seen(root: &gtk::Widget, text: &str) -> bool {
    find(root, &|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t == text)).is_some()
}

#[test]
fn templates() {
    let folder = std::env::temp_dir().join(format!("posy-plantillas-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("carpeta.xltx")).unwrap();
    for (name, age) in [("b.xltx", 20), ("a.XLSX", 10), (".oculta.xltx", 0), ("~$a.xlsx", 0), ("nota.txt", 0)] {
        let file = std::fs::File::create(folder.join(name)).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
    }
    let found = start::templates(&folder, &["xltx", "xlsx"]);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(found, ["a.XLSX", "b.xltx"].map(|name| folder.join(name)));
}
