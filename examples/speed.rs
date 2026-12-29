//! Lo que se para la app con listas largas en el panel: la vuelta más larga del bucle, en ms.
//! `CUANTOS` es el número de elementos. Se compara mejor con `--release` y sin nada más en marcha.
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use gtk::glib;
use posy_ui::{Search, Sidebar, View, icons, outline::Item, review, search::Hit, start};

/// Hace algo y deja correr la app hasta que lleva un rato quieta.
fn measure(name: &str, run: impl FnOnce()) {
    let begin = Instant::now();
    run();
    let mut longest = begin.elapsed();
    let mut last = Instant::now();
    let done = Rc::new(Cell::new(false));
    let beat = glib::timeout_add_local(Duration::from_millis(5), || glib::ControlFlow::Continue);
    let end = done.clone();
    glib::timeout_add_local_once(Duration::from_millis(1500), move || end.set(true));
    let mut busy = longest;
    while !done.get() {
        let start = Instant::now();
        glib::MainContext::default().iteration(false);
        let took = start.elapsed();
        if took > Duration::from_millis(3) {
            busy += took;
            last = Instant::now();
        }
        longest = longest.max(took);
    }
    beat.remove();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("{name:<44} parada {:>6.0}   trabajo {:>6.0}   listo a los {:>6.0}", ms(longest), ms(busy), ms(last - begin));
}

fn main() {
    adw::init().unwrap();
    let count: usize = std::env::var("CUANTOS").ok().and_then(|n| n.parse().ok()).unwrap_or(300);
    let sidebar = Sidebar::new("Diapositivas");
    let search = Search::new("Buscar", "Palabras completas", &[]);
    sidebar.set_search(&search.root);
    let window = adw::Window::builder().default_width(240).default_height(700).content(&sidebar.root).build();
    window.present();
    measure("abrir la ventana", || {});

    let kind = |name: &str, icon| review::Kind { name: name.into(), icon, none: Default::default() };
    sidebar.review.set_kinds(vec![kind("Comentarios", icons::COMMENT), kind("Ortografía", "tools-check-spelling-symbolic")]);
    let finding = |i: usize| review::Finding {
        id: format!("f{i}"),
        kind: i % 2,
        title: format!("Marta {i}"),
        text: "¿Ponemos aquí la foto del romero, o mejor la de la lavanda?".into(),
        detail: format!("Diapositiva {i}"),
        can_reply: i.is_multiple_of(2),
        actions: if i.is_multiple_of(2) { vec![] } else { vec![("apply", "Aplicar".into()), ("ignore", "Ignorar".into())] },
        more: vec![("delete", "Eliminar".into())],
        ..Default::default()
    };
    let findings: Vec<_> = (0..count).map(finding).collect();
    let mut all = findings.clone();
    measure("Revisión: abrir", || {
        sidebar.show(View::Review);
        sidebar.review.set(all.clone());
    });
    all[count / 2].text = "Cambiado".into();
    measure("Revisión: cambia una", || sidebar.review.set(all.clone()));
    all.remove(3);
    measure("Revisión: se quita una", || sidebar.review.set(all.clone()));
    for (i, f) in all.iter_mut().enumerate() {
        f.detail = format!("Diapositiva {}", i + 7);
    }
    measure("Revisión: cambian todas", || sidebar.review.set(all.clone()));
    measure("Revisión: filtrar", || sidebar.review.set_filter(Some(1)));
    measure("Revisión: quitar el filtro", || sidebar.review.set_filter(None));
    measure("Revisión: salir", || sidebar.show(View::Pages));
    measure("Revisión: volver", || sidebar.show(View::Review));

    let hits = |what: &str| -> Vec<Hit> {
        let text = |i: usize| format!("Texto {i} con jardín y más palabras");
        let hit = |i: usize| Hit { text: text(i), range: posy_ui::search::first(&text(i), what, false).unwrap(), place: (i / 5 + 1).to_string(), ..Default::default() };
        (0..count).map(hit).collect()
    };
    measure("Búsqueda: abrir", || {
        sidebar.show(View::Search);
        search.entry.set_text("jar");
        search.set(hits("jar"));
    });
    measure("Búsqueda: otra letra", || search.set(hits("jard")));
    let mut some = hits("jard");
    some.remove(3);
    measure("Búsqueda: un resultado menos", || search.set(some.clone()));
    measure("Búsqueda: ninguno", || search.set(vec![]));

    let mut items: Vec<_> = (0..count)
        .map(|i| Item { id: format!("i{i}"), label: format!("Elemento {i}"), icon: (i % 5 > 0).then_some(icons::TABLE), level: (i % 5).min(1) as u8, kind: Some(i % 5 % 2) })
        .collect();
    sidebar.outline.set_kinds(&["Títulos", "Tablas"]);
    measure("Estructura: abrir", || {
        sidebar.show(View::Outline);
        sidebar.outline.set(items.clone());
    });
    items[count / 2].label = "Cambiado".into();
    measure("Estructura: cambia uno", || sidebar.outline.set(items.clone()));
    measure("Estructura: filtrar", || sidebar.outline.set_kinds(&["Títulos"]));

    let card = |i: usize| start::Card { id: i.to_string(), name: format!("Plantilla {i}"), detail: None };
    let cards: Vec<_> = (0..count).map(card).collect();
    measure("Inicio: abrir", || {
        sidebar.set_starting(true);
        sidebar.start.set(start::Kind::Template, cards.clone());
    });
    measure("Inicio: una menos", || sidebar.start.set(start::Kind::Template, cards[1..].to_vec()));
}
