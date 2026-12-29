mod common;

use std::{cell::RefCell, rc::Rc};

use common::{find, settle};
use gtk::prelude::*;
use posy_ui::{
    Search,
    search::{Act, Hit, Query},
};

fn tips(search: &Search, tip: &str) -> Vec<gtk::Button> {
    let all = RefCell::new(vec![]);
    find(search.root.upcast_ref(), &|w| {
        if let Some(button) = w.downcast_ref::<gtk::Button>().filter(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| t == tip)) {
            all.borrow_mut().push(button.clone());
        }
        false
    });
    all.into_inner()
}

fn shows(search: &Search, text: &str) -> bool {
    find(search.root.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == text)).is_some()
}

fn list(search: &Search) -> gtk::ListBox {
    // El primero es el del desplegable del ámbito, si lo hay.
    find(search.root.upcast_ref(), &|w| w.is::<gtk::ListBox>() && w.has_css_class("navigation-sidebar")).and_downcast().unwrap()
}

fn selected(search: &Search) -> Option<i32> {
    list(search).selected_row().map(|row| row.index())
}

#[test]
fn search() {
    unsafe { std::env::set_var("LANGUAGE", "en") };
    gtk::init().unwrap();
    let search = Rc::new(Search::new("Search the Workbook", "Entire Cells", &["Workbook", "Sheet"]));
    let window = gtk::Window::builder().default_width(240).default_height(400).child(&search.root).build();
    let texts = Rc::new(RefCell::new(vec![("Gastos", "abono"), ("Gastos", "más abono"), ("Riego", "abono")]));
    let asked: Rc<RefCell<Vec<Query>>> = Rc::default();
    let acts: Rc<RefCell<Vec<Act>>> = Rc::default();
    let weak = Rc::downgrade(&search);
    let (source, log) = (texts.clone(), asked.clone());
    search.connect_find(move |query| {
        let hit = |(group, text): &(&str, &str)| {
            let range = posy_ui::search::first(text, &query.text, query.match_case)?;
            Some(Hit { text: text.to_string(), range, place: "A1".into(), group: group.to_string(), ..Default::default() })
        };
        weak.upgrade().unwrap().set(source.borrow().iter().filter_map(hit).collect());
        log.borrow_mut().push(query);
    });
    let log = acts.clone();
    search.connect_act(move |act| log.borrow_mut().push(act));

    search.refresh();
    search.entry.set_text("abono");
    settle();
    assert!(asked.borrow().is_empty(), "escondida no busca");
    window.present();
    settle();
    assert_eq!(asked.take(), [Query { text: "abono".into(), ..Default::default() }]);
    assert!(shows(&search, "Gastos") && shows(&search, "Riego") && !shows(&search, "No Results Found"));
    assert!(tips(&search, "Replace This Match").is_empty());
    assert!(search.root.measure(gtk::Orientation::Horizontal, -1).0 <= 240);

    // Intro va pasando por los resultados y vuelve al principio.
    for expected in [0, 1, 2, 0] {
        search.entry.emit_activate();
        assert_eq!(selected(&search), Some(expected));
    }
    search.step(false);
    assert_eq!(acts.take(), [0, 1, 2, 0, 2].map(Act::Go));

    // Un cambio del documento conserva el sitio, y varios seguidos se juntan en una búsqueda.
    texts.borrow_mut().push(("Riego", "sin abono"));
    (0..5).for_each(|_| search.refresh());
    settle();
    assert_eq!(asked.take().len(), 1);
    assert_eq!(selected(&search), Some(2));

    // Reemplazar uno lleva al que ocupa su sitio.
    search.start(true);
    settle();
    let entry = find(search.root.upcast_ref(), &|w| w.downcast_ref::<gtk::Entry>().is_some_and(|e| e.placeholder_text().is_some_and(|t| t == "Replace With")));
    entry.and_downcast::<gtk::Entry>().unwrap().set_text("compost");
    let buttons = tips(&search, "Replace This Match");
    assert_eq!(buttons.len(), 4);
    acts.take();
    buttons[3].emit_clicked();
    texts.borrow_mut()[3].1 = "sin compost";
    search.refresh();
    settle();
    assert_eq!(acts.take(), [Act::Replace(3, "compost".into()), Act::Go(2)]);
    tips(&search, "Replace All Matches")[0].emit_clicked();
    assert_eq!(acts.take(), [Act::ReplaceAll("compost".into())]);

    // Intro sin esperar a que se busque lo último escrito.
    search.entry.set_text("más");
    search.entry.emit_activate();
    assert_eq!(acts.take(), [Act::Go(0)]);
    assert_eq!(list(&search).observe_children().n_items(), 2, "un grupo y una fila");

    search.entry.set_text("nada");
    settle();
    assert!(shows(&search, "No Results Found"));
    assert!(!tips(&search, "Replace All Matches")[0].is_sensitive());
    search.entry.set_text("");
    settle();
    assert!(shows(&search, "Search the Workbook"));
    assert!(asked.take().iter().all(|query| !query.text.is_empty()), "sin texto no se busca");

    texts.replace((0..400).map(|_| ("", "abono")).collect());
    search.entry.set_text("abono");
    let rows = || list(&search).observe_children().n_items();
    // Se llena poco a poco.
    assert!(
        (0..20).any(|_| {
            settle();
            rows() == 300
        }),
        "{}",
        rows()
    );
    // Ir a una fila que falta la pone, con las de encima.
    search.entry.set_text("abon");
    search.step(false);
    assert_eq!(selected(&search), Some(299));
    assert!(shows(&search, "400 results. The first 300 are listed."));
    search.step(false);
    settle();
    let place = list(&search).adjustment().unwrap();
    assert!(place.value() + place.page_size() > place.upper() - 2.0, "se ve la fila elegida");
    search.entry.emit_by_name::<()>("stop-search", &[]);
    assert_eq!(acts.take(), [Act::Go(299), Act::Go(298), Act::Close]);
}
