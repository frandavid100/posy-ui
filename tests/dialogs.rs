mod common;

use std::{cell::RefCell, fmt::Debug, future::Future, rc::Rc};

use adw::prelude::*;
use common::{find, settle};
use gtk::glib;
use posy_ui::dialogs::{self, Changes, Losses, Protection, Unsaved};

/// Abre el diálogo, hace algo con él y devuelve la respuesta.
fn answer<T: Debug + 'static>(window: &adw::Window, ask: impl Future<Output = T> + 'static, act: impl Fn(&adw::AlertDialog)) -> T {
    let result = Rc::new(RefCell::new(None));
    let put = result.clone();
    glib::spawn_future_local(async move { *put.borrow_mut() = Some(ask.await) });
    settle();
    let dialog: adw::AlertDialog = window.visible_dialog().and_downcast().unwrap();
    act(&dialog);
    settle();
    result.take().unwrap()
}

/// Pulsa el botón que da esa respuesta.
fn press(dialog: &adw::AlertDialog, id: &str) {
    let label = dialog.response_label(id);
    let is_it = |w: &gtk::Widget| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.label().is_some_and(|l| l == label) && b.is_mapped());
    find(dialog.upcast_ref(), &is_it).and_downcast::<gtk::Button>().unwrap().emit_clicked();
}

#[test]
fn dialogs() {
    adw::init().unwrap();
    let window = adw::Window::builder().default_width(800).default_height(600).content(&gtk::Label::new(None)).build();
    window.present();
    settle();
    let w = || window.clone();

    for (id, expected) in [("cancel", Changes::Cancel), ("discard", Changes::Discard), ("save", Changes::Save)] {
        let parent = w();
        let got = answer(&window, async move { dialogs::ask_save(&parent, "a {name}.xlsx").await }, |d| {
            assert!(d.heading().unwrap().contains("a {name}.xlsx"));
            press(d, id);
        });
        assert_eq!(got, expected);
    }
    let parent = w();
    let got = answer(&window, async move { dialogs::ask_save(&parent, "a").await }, |d| {
        d.close();
    });
    assert_eq!(got, Changes::Cancel, "cerrar el diálogo no pierde nada");

    let files = [("a", Some("/a")), ("b", None), ("c", None)].map(|(name, place)| Unsaved { name: name.into(), place: place.map(Into::into) });
    let is_check = |w: &gtk::Widget| w.is::<gtk::CheckButton>();
    for (id, expected) in [("save", Some(vec![false, true, true])), ("discard", Some(vec![false; 3])), ("cancel", None)] {
        let (parent, files) = (w(), files.clone());
        let got = answer(&window, async move { dialogs::ask_save_all(&parent, &files).await }, |d| {
            find(d.upcast_ref(), &is_check).and_downcast::<gtk::CheckButton>().unwrap().set_active(false);
            assert!(d.is_response_enabled("save"));
            press(d, id);
        });
        assert_eq!(got, expected);
    }
    let (parent, one) = (w(), files[..1].to_vec());
    assert_eq!(answer(&window, async move { dialogs::ask_save_all(&parent, &one).await }, |d| press(d, "save")), Some(vec![true]));

    let parent = w();
    assert!(answer(&window, async move { dialogs::save_failed(&parent, "a", "Sin espacio").await }, |d| press(d, "elsewhere")));

    for (id, expected) in [("copy", Losses::Copy), ("overwrite", Losses::Overwrite), ("cancel", Losses::Cancel)] {
        let parent = w();
        let got = answer(&window, async move { dialogs::ask_losses(&parent, "Porque sí.", &["Una".into()], true).await }, |d| {
            assert!(d.heading().unwrap().contains("Would"), "se sabe qué se pierde");
            press(d, id);
        });
        assert_eq!(got, expected);
    }
    let parent = w();
    answer(&window, async move { dialogs::ask_losses(&parent, "Porque sí.", &[], false).await }, |d| {
        assert!(!d.has_response("overwrite"));
        assert!(d.heading().unwrap().contains("Could"), "solo es posible");
        press(d, "copy");
    });

    let entries = |d: &adw::AlertDialog| -> Vec<gtk::PasswordEntry> {
        let first = find(d.upcast_ref(), &|w| w.is::<gtk::PasswordEntry>()).unwrap();
        std::iter::successors(Some(first), |w| w.next_sibling()).filter_map(|w| w.downcast().ok()).collect()
    };
    for (id, wrong, expected) in [("open", false, Some("sí")), ("open", true, Some("sí")), ("cancel", false, None)] {
        let parent = w();
        let got = answer(&window, async move { dialogs::ask_password(&parent, "a {name}.xlsx", wrong).await }, |d| {
            assert!(d.body().contains("a {name}.xlsx") && d.body().contains("again") == wrong);
            let entry = &entries(d)[0];
            assert!(entry.focus_child().is_some(), "se puede escribir directamente");
            entry.set_text("sí");
            press(d, id);
        });
        assert_eq!(got.as_deref(), expected);
    }
    for (id, expected) in [("protect", Protection::Set("sí".into())), ("remove", Protection::Remove), ("cancel", Protection::Cancel)] {
        let parent = w();
        let got = answer(&window, async move { dialogs::ask_protection(&parent, true, "Y además.").await }, |d| {
            assert!(d.body().ends_with("you. Y además."));
            let fields = entries(d);
            assert!(!d.is_response_enabled("protect"), "sin contraseña");
            fields[0].set_text("sí");
            assert!(!d.is_response_enabled("protect") && !fields[1].has_css_class("error"), "falta repetirla");
            fields[1].set_text("no");
            assert!(!d.is_response_enabled("protect") && fields[1].has_css_class("error"));
            fields[1].set_text("sí");
            assert!(d.is_response_enabled("protect") && !fields[1].has_css_class("error"));
            press(d, id);
        });
        assert_eq!(got, expected);
        assert!(!format!("{got:?}").contains("sí"), "la contraseña no se escribe en los registros");
    }
    let parent = w();
    answer(&window, async move { dialogs::ask_protection(&parent, false, "").await }, |d| {
        assert!(!d.has_response("remove") && d.body().ends_with("you."));
        press(d, "cancel");
    });
    window.destroy();
}
