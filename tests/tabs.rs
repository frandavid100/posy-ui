//! Con el ratón de verdad, que se mueve con XTest: cada caso cierra la app si no se cuida la barra.
#![cfg(target_os = "linux")]
mod common;

use std::{
    ffi::{c_char, c_int, c_uint, c_ulong, c_void},
    io::Write,
};

use common::{find, settle};
use gtk::{glib, prelude::*};
use posy_ui::tabs;

struct Mouse {
    screen: *mut c_void,
    x11: libloading::Library,
    test: libloading::Library,
}

impl Mouse {
    fn new() -> Self {
        unsafe {
            let x11 = libloading::Library::new("libX11.so.6").unwrap();
            let test = libloading::Library::new("libXtst.so.6").unwrap();
            let open: libloading::Symbol<unsafe extern "C" fn(*const c_char) -> *mut c_void> = x11.get(b"XOpenDisplay").unwrap();
            let screen = open(std::ptr::null());
            assert!(!screen.is_null());
            Self { screen, x11, test }
        }
    }

    fn send(&self) {
        unsafe {
            let sync: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_int) -> c_int> = self.x11.get(b"XSync").unwrap();
            sync(self.screen, 0);
        }
        wait(60);
    }

    fn go(&self, (x, y): (i32, i32)) {
        unsafe {
            let motion: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, c_ulong) -> c_int> = self.test.get(b"XTestFakeMotionEvent").unwrap();
            motion(self.screen, -1, x, y, 0);
        }
        self.send();
    }

    fn button(&self, down: bool) {
        unsafe {
            let button: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_uint, c_int, c_ulong) -> c_int> = self.test.get(b"XTestFakeButtonEvent").unwrap();
            button(self.screen, 1, down.into(), 0);
        }
        self.send();
    }

    /// Pulsa en `from` y pasa por los demás sitios.
    fn drag(&self, from: (i32, i32), to: &[(i32, i32)]) {
        self.go(from);
        self.button(true);
        to.iter().for_each(|at| self.go(*at));
    }
}

fn wait(ms: u64) {
    let end = glib::monotonic_time() + ms as i64 * 1000;
    while glib::monotonic_time() < end {
        if !glib::MainContext::default().iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

/// Una ventana con pestañas; con `inside`, cada una lleva dentro su propia barra.
struct App {
    view: adw::TabView,
    bar: adw::TabBar,
    window: adw::Window,
    safe: bool,
}

impl App {
    fn new(safe: bool, inside: bool) -> Self {
        let app = Self::empty(safe, inside);
        for i in 0..3 {
            app.open(i, inside);
        }
        app.view.set_selected_page(&app.view.nth_page(0));
        app.window.present();
        wait(900);
        app
    }

    fn empty(safe: bool, inside: bool) -> Self {
        let view = adw::TabView::new();
        let bar = adw::TabBar::builder().view(&view).build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if !inside {
            root.append(&bar);
        }
        view.set_vexpand(true);
        root.append(&view);
        let window = adw::Window::builder().default_width(600).default_height(300).content(&root).build();
        let app = Self { view, bar, window, safe };
        if safe {
            tabs::watch(&app.bar);
        }
        app.view.connect_close_page(move |view, page| {
            if safe {
                assert!(tabs::close(view, page, true))
            } else {
                view.close_page_finish(page, true)
            }
            glib::Propagation::Stop
        });
        app.view.connect_create_window(move |_| {
            let other = App::empty(safe, false);
            other.window.present();
            Some(other.view.clone())
        });
        app
    }

    fn open(&self, name: usize, inside: bool) {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if inside {
            let bar = adw::TabBar::builder().view(&self.view).build();
            if self.safe {
                tabs::watch(&bar);
            }
            content.append(&bar);
        }
        self.view.append(&content).set_title(&format!("Tab {name}"));
    }

    /// Un punto de la pestaña `i`, en la pantalla: sin gestor de ventanas, la ventana está en la esquina.
    fn at(&self, i: i32, part: f32) -> (i32, i32) {
        let title = self.view.nth_page(i).title();
        let label = find(self.window.upcast_ref(), &|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == title)).unwrap();
        let tab = std::iter::successors(Some(label), |w| w.parent()).find(|w| w.css_name() == "tab").unwrap();
        let area = tab.compute_bounds(&self.window).unwrap();
        let (dx, dy) = self.window.surface_transform();
        ((area.x() + area.width() * part + dx as f32) as i32, (area.y() + area.height() / 2.0 + dy as f32) as i32)
    }
}

const CASES: [&str; 7] = ["place", "drop", "close", "close-dragged", "open", "inside", "view"];

/// Hace lo que cierra la app.
fn provoke(case: &str, safe: bool) {
    let mouse = Mouse::new();
    let app = App::new(safe, case == "inside");
    let (first, last) = (app.at(0, 0.3), app.at(2, 0.3));
    match case {
        // La última que se movió quedó en el tercer lugar, y ya no hay tres: se saca otra de un tirón.
        "place" => {
            app.view.reorder_page(&app.view.nth_page(0), 2);
            wait(600);
            app.view.close_page(&app.view.nth_page(2));
            wait(900);
            let first = app.at(0, 0.3);
            mouse.drag(first, &[(first.0, first.1 + 150)]);
        }
        // Se suelta una en su sitio y, antes de que acabe de colocarse, se cierra la que tiene delante.
        "drop" => {
            mouse.drag(last, &[(last.0 - 30, last.1), (last.0 - 50, last.1)]);
            mouse.button(false);
            app.view.close_page(&app.view.nth_page(1));
        }
        // Se arrastra una hasta el final, se cierra otra y se saca la primera de un tirón.
        "close" => {
            mouse.drag(first, &[(first.0 + 60, first.1), last, (last.0 + 30, last.1)]);
            app.view.close_page(&app.view.nth_page(1));
            wait(300);
            mouse.go((last.0, last.1 + 150));
        }
        // Se cierra la misma que se arrastra, o se abre otra.
        "close-dragged" | "open" => {
            mouse.drag(first, &[(first.0 + 30, first.1), (first.0 + 60, first.1)]);
            if case == "open" {
                app.open(3, false)
            } else {
                app.view.close_page(&app.view.nth_page(0))
            }
            for i in 1..8 {
                mouse.go((first.0 + 60 + i * 12, first.1));
            }
            mouse.go((first.0 + 150, first.1 + 150));
        }
        // Se pulsa la × de una que no está a la vista y se tira de golpe.
        "inside" => {
            let cross = app.at(2, 0.92);
            mouse.go(cross);
            wait(300);
            mouse.drag(cross, &[(cross.0 - 30, cross.1 + 150), (cross.0 - 60, cross.1 + 150)]);
        }
        // La barra pasa a otra ventana mientras una pestaña se cierra.
        _ => {
            let other = adw::TabView::new();
            app.view.close_page(&app.view.nth_page(1));
            wait(50);
            if safe {
                tabs::change_view(&app.bar, &other)
            } else {
                app.bar.set_view(Some(&other))
            }
            wait(600);
            app.bar.set_view(Some(&app.view));
        }
    }
    mouse.button(false);
    mouse.go(last);
    wait(900);
}

/// Sigue funcionando lo de siempre: elegir, ordenar y sacar a otra ventana.
fn usual(safe: bool) {
    let mouse = Mouse::new();
    let app = App::new(safe, false);
    let page = app.view.nth_page(0);
    let middle = app.at(1, 0.3);
    mouse.drag(middle, &[]);
    mouse.button(false);
    assert_eq!(app.view.selected_page(), Some(app.view.nth_page(1)), "un clic no la elige");
    let (first, last) = (app.at(0, 0.5), app.at(2, 0.5));
    mouse.drag(first, &[(first.0 + 40, first.1), (last.0, last.1), (last.0 + 5, last.1)]);
    mouse.button(false);
    wait(600);
    assert_eq!(app.view.nth_page(2), page, "no se puede ordenar");
    let from = app.at(0, 0.5);
    mouse.drag(from, &[(from.0, from.1 + 150), (from.0, from.1 + 300), (from.0, 420), (from.0 + 5, 425)]);
    wait(300);
    mouse.button(false);
    wait(1200);
    // Queda en el aire: sin gestor de ventanas no hay dónde soltarla.
    assert_eq!(app.view.n_pages(), 2, "no se puede sacar");
}

#[test]
fn dragging_tabs_never_closes_the_app() {
    const CASE: &str = "POSY_TABS";
    if let Ok(case) = std::env::var(CASE) {
        adw::init().unwrap();
        settle();
        match case.strip_prefix("raw-") {
            Some("usual") => usual(false),
            None if case == "usual" => usual(true),
            Some(case) => provoke(case, false),
            None => provoke(&case, true),
        }
        return;
    }
    let run = |case: String| {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("dragging_tabs_never_closes_the_app")
            .arg("--nocapture")
            .env(CASE, case)
            .env("GDK_BACKEND", "x11")
            // Lo que se libera se ensucia: usarlo después no puede salir bien por casualidad.
            .env("MALLOC_PERTURB_", "85")
            .output()
            .unwrap();
        (output.status.success(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let old = unsafe { adw::ffi::adw_get_minor_version() } == 5;
    for case in CASES {
        let (fine, said) = run(case.into());
        assert!(fine, "{case}: {said}");
        let (fine, _) = run(format!("raw-{case}"));
        // A la salida de errores tal cual, para verlo en GitHub aunque la prueba pase.
        let _ = writeln!(std::io::stderr(), "{case}, sin la pieza: {}", if fine { "aguanta" } else { "se cierra" });
        // Si no se cierra sola, el caso no prueba nada. Estos dos no cierran la 1.5, y en una
        // libadwaita más nueva puede que esté arreglado.
        assert!(!fine || !old || ["open", "inside"].contains(&case), "{case} ya no cierra la app");
    }
    let (fine, said) = run("usual".into());
    assert!(fine, "{said}");
}
