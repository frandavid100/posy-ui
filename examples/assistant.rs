//! El asistente en el panel, sin conectarse a nada: las conversaciones están escritas aquí.
//! `APP` es leaf, stem o petal; `ESCENA`, vacio, cambio, larga, espera, error o ajustes. `PANEL` es el ancho.
//! `FONDO` es una captura que hace de ventana bajo los ajustes.
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use posy_ui::{
    Assistant,
    assistant::{Act, Decision, Proposal},
};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id("io.github.frandavid100.posy.assistant").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &adw::Application) {
    let size = |name: &str, default: i32| env(name).parse().unwrap_or(default);
    let width = size("PANEL", 240);
    let window = adw::ApplicationWindow::builder().application(app).default_width(width + 400).decorated(false).default_height(size("ALTO", 840)).build();
    if env("ESCENA") == "ajustes" {
        window.set_default_width(1024);
        window.set_content(Some(&gtk::Picture::builder().file(&gtk::gio::File::for_path(env("FONDO"))).content_fit(gtk::ContentFit::Fill).can_shrink(true).build()));
        window.present();
        settings(&window);
        return;
    }
    let header = adw::HeaderBar::builder().show_end_title_buttons(false).title_widget(&adw::WindowTitle::new("Revisión", "")).build();
    header.pack_start(&gtk::ToggleButton::builder().icon_name("edit-find-symbolic").build());
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&gtk::gio::Menu::new()).build());
    let (whole, ideas): (_, [&str; 3]) = match env("APP").as_str() {
        "stem" => ("Hoja", ["Explicar la fórmula", "Escribir una fórmula", "Buscar errores"]),
        "petal" => ("Presentación", ["Corregir", "Acortar", "Traducir"]),
        _ => ("Documento", ["Corregir", "Resumir", "Traducir"]),
    };
    let chat = Rc::new(Assistant::new(&["Selección", whole]));
    chat.set_hint("Pregunta o pide cambios");
    chat.set_notice("Lo que escribas y lo que elijas arriba se envía a Mistral.");
    chat.set_suggestions(&ideas);
    let weak = Rc::downgrade(&chat);
    chat.connect_act(move |act| {
        println!("{act:?}");
        let Some(chat) = weak.upgrade() else { return };
        match act {
            Act::Send(said, _) => {
                chat.say(&said);
                chat.start();
            }
            Act::Accept(id) => chat.decide(&id, Some(Decision::Accepted)),
            Act::Discard(id) => chat.decide(&id, Some(Decision::Discarded)),
            Act::Stop => chat.finish(),
            _ => {}
        }
    });
    let sidebar = adw::ToolbarView::builder().content(&chat.root).build();
    sidebar.add_top_bar(&header);
    let proposal = |title: &str, text: &str, detail: &str| Proposal { id: title.into(), title: title.into(), text: text.into(), detail: detail.into() };
    let answer = |said: &str, reply: &str| {
        chat.say(said);
        chat.start();
        chat.append(reply);
        chat.finish();
    };
    match (env("ESCENA").as_str(), env("APP").as_str()) {
        ("vacio", _) => {}
        ("espera", _) => {
            chat.say("Resume el documento en tres líneas");
            chat.start();
        }
        ("error", _) => {
            chat.say("Resume el documento en tres líneas");
            chat.start();
            chat.fail("Mistral no acepta la clave. Cámbiala en Asistente de IA…, en el menú principal.", true);
        }
        ("larga", _) => {
            chat.set_scope(1);
            answer(
                "¿Qué le falta a esta guía para llevarla a un colegio?",
                "Está casi lista. Para una visita con niños añadiría tres cosas:\n\n1. **Un juego sencillo**, como contar cuántas ranas oyen en cinco minutos.\n2. **Normas cortas**: no dar pan a los patos, no levantar las piedras y no acercarse solos a la orilla.\n3. **La duración**. Con niños de seis a ocho años, una hora es suficiente.\n\nEl apartado «Prepara tu visita» es el mejor sitio para las normas y la duración.",
            );
            if env("TABLA").is_empty() {
                answer("Haz una tabla con qué llevar en cada estación", "Te propongo una tabla de cuatro filas para «Prepara tu visita».");
                chat.propose(&proposal("Tabla nueva", "Estación, qué ponerse y qué llevar", "Página 3, después de la lista"));
            } else {
                answer(
                    "Haz una tabla con qué llevar en cada estación",
                    "| Estación | Qué ponerse | Qué llevar |\n|--|--|--|\n| Primavera | Impermeable | Prismáticos |\n| Verano | Gorra | Agua y crema solar |\n| Otoño | Botas | Cuaderno |\n| Invierno | Abrigo y guantes | Termo |",
                );
            }
        }
        (_, "stem") => {
            chat.set_scope(1);
            answer(
                "¿Cuánto más recogimos en agosto que en junio?",
                "En agosto, 49 kg, y en junio, 37 kg: **12 kg más**, un 32 %.\n\nCasi todo viene de los tomates, que pasaron de 6 a 19 kg.",
            );
            answer("Añade una columna con el porcentaje de cada cultivo", "La he puesto junto al total, con esta fórmula:\n\n```\n=F6/F$12\n```");
            chat.propose(&proposal("8 celdas nuevas", "Columna «Del total», en porcentaje", "Cosecha, G5:G12"));
        }
        (_, "petal") => {
            chat.set_scope(1);
            answer(
                "Traduce al inglés la diapositiva 2",
                "He traducido el título y los textos de las tres plantas. Las imágenes siguen igual.\n\n«Caléndula» es *marigold*, el nombre más corriente en inglés.",
            );
            chat.propose(&proposal("7 textos cambiados", "Three plants to start with", "Diapositiva 2"));
        }
        _ => {
            answer("Hazlo más cercano y di que es a las diez", "He añadido la hora y una pregunta al final, para que suene a invitación.");
            chat.propose(&proposal("Texto cambiado", "El primer sábado de cada mes, a las diez, limpiamos juntos la orilla. ¿Te apuntas?", "Página 4"));
        }
    }
    let split = adw::OverlaySplitView::builder().sidebar(&sidebar).content(&gtk::Box::default()).min_sidebar_width(f64::from(width)).max_sidebar_width(f64::from(width)).build();
    window.set_content(Some(&split));
    window.connect_destroy(move |_| {
        let _ = &chat;
    });
    window.present();
}

/// La ventana de verdad. Con `BASE`, la de un servidor simulado; `SERVICIO` es su nombre y `CLAVE`, una inventada.
#[cfg(feature = "ai")]
fn settings(window: &adw::ApplicationWindow) {
    use posy_ui::conversation::posy_ai::{Account, Key, Service};
    let account = Service::from_id(&env("SERVICIO")).map(|service| {
        let account = Account::new(service).key(Key::new(&env("CLAVE"))).model(&env("MODELO"));
        if env("BASE").is_empty() { account } else { account.base(&env("BASE")) }
    });
    let dialog = posy_ui::assistant_settings::show(window, "io.github.frandavid100.posy.assistant", "Posy", account, |now| println!("{now:?}"));
    // `ESCRIBE` es una clave inventada, puesta como si la escribiera el usuario. Sin D-Bus no se puede guardar.
    if !env("ESCRIBE").is_empty() {
        fn key(widget: &gtk::Widget) -> Option<adw::PasswordEntryRow> {
            widget.downcast_ref().cloned().or_else(|| std::iter::successors(widget.first_child(), |child| child.next_sibling()).find_map(|child| key(&child)))
        }
        let row = key(dialog.upcast_ref()).unwrap();
        row.set_text(&env("ESCRIBE"));
        row.emit_by_name::<()>("apply", &[]);
    }
}

#[cfg(not(feature = "ai"))]
fn settings(_: &adw::ApplicationWindow) {
    eprintln!("Los ajustes necesitan --features ai");
}
