mod common;

use std::{
    cell::{Cell, RefCell},
    fs,
    path::Path,
    rc::Rc,
};

use adw::prelude::*;
use common::{button, settle};
use gtk::glib;
use posy_ui::{FileWatch, Stamp, dialogs::Losses};

fn wait() {
    (0..3).for_each(|_| settle());
}

fn press(window: &adw::Window, text: &str) {
    button(&window.visible_dialog().expect("tiene que preguntar"), text).unwrap().emit_clicked();
    settle();
}

fn before_saving(watch: &Rc<FileWatch>, window: &adw::Window, path: &Path) -> Rc<Cell<Option<Losses>>> {
    let got = Rc::new(Cell::new(None));
    let (watch, window, path, put) = (watch.clone(), window.clone(), path.to_path_buf(), got.clone());
    glib::spawn_future_local(async move { put.set(Some(watch.before_saving(&window, &path).await)) });
    settle();
    got
}

#[test]
fn watch() {
    adw::init().unwrap();
    let folder = std::env::temp_dir().join(format!("posy-watch-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let (path, other) = (folder.join("a <b> {name}.xlsx"), folder.join("otro.xlsx"));
    fs::write(&path, "uno").unwrap();

    let (dirty, did) = (Rc::new(Cell::new(false)), Rc::new(RefCell::new(Vec::new())));
    let (now, reloaded, copied) = (dirty.clone(), did.clone(), did.clone());
    let watch = Rc::new(FileWatch::new(move || now.get(), move || reloaded.borrow_mut().push("recargar"), move || copied.borrow_mut().push("copia")));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&watch.root);
    let window = adw::Window::builder().default_width(700).default_height(500).content(&content).build();
    window.present();
    settle();
    let shown = || watch.root.is_revealed();
    let follow = |path: &Path| watch.follow(Some((path, Stamp::of(path))));

    // Sin archivo, o sin cambios, no hay nada que decir.
    assert!(!watch.changed() && !shown());
    follow(&path);
    wait();
    assert!(!shown());
    assert_eq!(before_saving(&watch, &window, &path).get(), Some(Losses::Overwrite));

    // Otro escribe encima: sale solo, y al guardar se pregunta.
    fs::write(&path, "cuatro").unwrap();
    wait();
    assert!(shown() && watch.changed());
    for (label, expected) in [("Cancel", Losses::Cancel), ("Save a Copy…", Losses::Copy), ("Overwrite", Losses::Overwrite)] {
        let got = before_saving(&watch, &window, &path);
        assert_eq!(got.get(), None);
        press(&window, label);
        assert_eq!(got.get(), Some(expected));
        assert!(watch.changed(), "contestar no da el cambio por visto");
    }
    let got = before_saving(&watch, &window, &path);
    window.visible_dialog().unwrap().close();
    settle();
    assert_eq!(got.get(), Some(Losses::Cancel), "cerrar el diálogo no pisa nada");
    assert_eq!(before_saving(&watch, &window, &other).get(), Some(Losses::Overwrite), "en otro archivo no pisa el cambio");

    // Recargar: directo si no hay nada que perder; si lo hay, pregunta.
    let reload = || {
        button(&watch.root, "Reload").unwrap().emit_clicked();
        settle();
    };
    reload();
    assert_eq!(did.take(), ["recargar"]);
    dirty.set(true);
    for (label, expected) in [("Cancel", None), ("Save a Copy…", Some("copia")), ("Discard and Reload", Some("recargar"))] {
        reload();
        assert!(did.borrow().is_empty(), "pregunta antes");
        press(&window, label);
        assert_eq!(did.take().first().copied(), expected);
    }
    follow(&path);
    assert!(!shown(), "ya es el que se ve");

    // Sustituido por otro archivo, como guardan casi todos los programas; dos veces.
    for text in ["sustituido", "sustituido otra vez"] {
        fs::write(&other, text).unwrap();
        fs::rename(&other, &path).unwrap();
        wait();
        assert!(shown(), "{text}");
        follow(&path);
        assert!(!shown());
    }

    // Lo que guarda la app no es de otro.
    let saving = watch.saving();
    fs::write(&path, "lo de la app").unwrap();
    wait();
    assert!(!shown());
    follow(&path);
    drop(saving);
    wait();
    assert!(!shown());
    // Pero si cambia mientras tanto y la app no llega a guardar, sí.
    let saving = watch.saving();
    fs::write(&path, "lo de otro, mientras").unwrap();
    wait();
    drop(saving);
    assert!(shown());

    // Cambiado entre leerlo y seguirlo.
    let before = Stamp::of(&path);
    fs::write(&path, "justo entonces").unwrap();
    watch.follow(Some((&path, before)));
    assert!(shown());

    // Borrado, no hay nada que pisar. Si vuelve distinto, sí.
    follow(&path);
    fs::remove_file(&path).unwrap();
    wait();
    assert!(!shown() && !watch.changed());
    fs::write(&path, "de vuelta").unwrap();
    wait();
    assert!(shown());

    // Guardado con otro nombre: el de antes ya no importa.
    follow(&path);
    fs::write(&other, "copia").unwrap();
    follow(&other);
    fs::write(&path, "el de antes").unwrap();
    wait();
    assert!(!shown());

    watch.set_autosave(true);
    fs::write(&other, "copia cambiada").unwrap();
    wait();
    assert!(shown() && watch.root.title().contains("paused"));

    // Movido con el guardado automático: no se crea otra vez solo, y lo dice si hay algo que guardar.
    follow(&other);
    dirty.set(false);
    let away = folder.join("movido.xlsx");
    fs::rename(&other, &away).unwrap();
    wait();
    assert!(!shown() && watch.changed(), "sin cambios no hay nada que decir");
    dirty.set(true);
    assert!(watch.changed() && shown() && watch.root.title().contains("no longer in its folder"));
    button(&watch.root, "Save a Copy…").unwrap().emit_clicked();
    settle();
    assert_eq!(did.take(), ["copia"]);
    assert_eq!(before_saving(&watch, &window, &other).get(), Some(Losses::Overwrite), "a mano se crea otra vez");
    // Vuelve igual: se sigue como si nada. Vuelve distinto: es de otro.
    fs::rename(&away, &other).unwrap();
    wait();
    assert!(!shown() && !watch.changed());
    fs::remove_file(&other).unwrap();
    wait();
    assert!(shown());
    fs::write(&other, "distinto").unwrap();
    wait();
    assert!(shown() && watch.root.title().contains("paused"));
    watch.follow(None);
    assert!(!shown());

    // A través de un enlace, que es lo que se abre; cambia el de verdad.
    #[cfg(unix)]
    {
        let link = folder.join("enlace.xlsx");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        follow(&link);
        fs::write(&other, "por detrás del enlace").unwrap();
        wait();
        assert!(shown());
    }
    fs::remove_dir_all(&folder).unwrap();
}
