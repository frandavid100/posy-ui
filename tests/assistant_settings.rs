//! La ventana de ajustes, con un servidor simulado y sin llavero: nunca se toca el de verdad.
mod common;

use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    rc::Rc,
};

use adw::prelude::*;
use common::{find, settle};
use posy_ui::{
    assistant_settings::{restore, show},
    conversation::posy_ai::{Account, Service},
};

/// Da la lista a quien lleva la clave «good».
fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
            let good = lines.iter().any(|line| line.ends_with("Bearer good"));
            let (status, body) = if good { ("200 OK", r#"{"data":[{"id":"one"},{"id":"two"}]}"#) } else { ("401 Unauthorized", "{}") };
            write!(stream, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    base
}

fn row<T: IsA<gtk::Widget> + IsA<adw::PreferencesRow>>(root: &impl IsA<gtk::Widget>, title: &str) -> Option<T> {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<T>().is_some_and(|row| row.title() == title)).and_downcast()
}

fn sees(root: &impl IsA<gtk::Widget>, text: &str) -> bool {
    find(root.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains(text))).is_some()
}

#[test]
fn settings() {
    unsafe {
        std::env::set_var("LANGUAGE", "en");
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nada");
    }
    if cfg!(not(target_os = "linux")) {
        return;
    }
    adw::init().unwrap();
    let base = serve();
    let window = adw::Window::builder().default_width(700).default_height(800).content(&gtk::Box::default()).build();
    window.present();
    let log = Rc::new(RefCell::new(vec![]));
    let open = |account| {
        let log = log.clone();
        let dialog = show(&window, "io.github.frandavid100.posy.prueba", "Posy", account, move |now: Option<Account>| {
            log.borrow_mut().push(now.map(|a| (a.service, a.key.map(|key| key.reveal().to_string()).unwrap_or_default(), a.model)));
        });
        settle();
        dialog
    };

    // Apagado: solo se elige el servicio. Elegir uno sin clave todavía no enciende nada.
    let dialog = open(None);
    let service: adw::ComboRow = row(&dialog, "Service").unwrap();
    assert!(sees(&dialog, "nothing is sent") && row::<adw::PasswordEntryRow>(&dialog, "API Key").is_none());
    service.set_selected(3);
    settle();
    assert!(sees(&dialog, "are sent to Mistral") && sees(&dialog, "console.mistral.ai"));
    assert!(log.borrow().is_empty());

    // Otro, en este equipo, con una clave mala y otra buena.
    service.set_selected(6);
    settle();
    assert!(sees(&dialog, "Write the address") && !sees(&dialog, "Get a Key"));
    let address: adw::EntryRow = row(&dialog, "Address").unwrap();
    address.set_text(&base);
    address.emit_by_name::<()>("apply", &[]);
    settle();
    let key: adw::PasswordEntryRow = row(&dialog, "API Key, If It Needs One").unwrap();
    assert!(key.has_css_class("error") && sees(&dialog, "does not accept this key"));
    assert!(row::<adw::EntryRow>(&dialog, "Model").is_some(), "sin lista, el modelo se escribe");
    key.set_text(" good ");
    key.emit_by_name::<()>("apply", &[]);
    settle();
    assert!(!key.has_css_class("error") && !sees(&dialog, "does not accept this key"));
    assert!(sees(&dialog, "could not be saved in the system keyring"));
    let model: adw::ComboRow = row(&dialog, "Model").unwrap();
    model.set_selected(1);
    let other = |model: &str| Some((Service::Other, "good".to_string(), model.to_string()));
    assert_eq!(log.take(), [other("one"), other("two")]);

    // Quitarlo lo apaga en el momento.
    service.set_selected(0);
    settle();
    assert!(row::<adw::ComboRow>(&dialog, "Model").is_none());
    assert_eq!(log.take(), [None]);
    dialog.force_close();
    settle();

    // Al volver, lo elegido sigue aunque ya no salga en la lista. Lo escrito sin confirmar vale al cerrar.
    let account = Account::new(Service::Other).base(&base).model("old");
    let dialog = open(Some(account.clone()));
    assert!(log.borrow().is_empty());
    row::<adw::PasswordEntryRow>(&dialog, "API Key, If It Needs One").unwrap().set_text("good");
    dialog.force_close();
    settle();
    assert_eq!(log.take(), [other("old")]);

    // Sin llavero, la cuenta guardada vuelve sin la clave.
    let back = Rc::new(RefCell::new(vec![]));
    for saved in ["", &account.save()] {
        let back = back.clone();
        restore("io.github.frandavid100.posy.prueba", saved, move |account| back.borrow_mut().push(account));
    }
    settle();
    assert_eq!(back.take(), [None, Some(account)]);
}
