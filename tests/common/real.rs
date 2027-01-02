//! El ratón y el teclado de verdad, con XTest.
#![allow(dead_code)]
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

use gtk::{gdk, glib};

pub struct Real {
    screen: *mut c_void,
    x11: libloading::Library,
    test: libloading::Library,
}

impl Real {
    pub fn new() -> Self {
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

    pub fn go(&self, (x, y): (i32, i32)) {
        unsafe {
            let motion: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, c_ulong) -> c_int> = self.test.get(b"XTestFakeMotionEvent").unwrap();
            motion(self.screen, -1, x, y, 0);
        }
        self.send();
    }

    pub fn button(&self, down: bool) {
        unsafe {
            let button: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_uint, c_int, c_ulong) -> c_int> = self.test.get(b"XTestFakeButtonEvent").unwrap();
            button(self.screen, 1, down.into(), 0);
        }
        self.send();
    }

    /// Pulsa una tecla y la suelta. Llega a la ventana que tiene el ratón encima.
    pub fn key(&self, key: gdk::Key) {
        use glib::translate::IntoGlib;
        unsafe {
            let code: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_ulong) -> u8> = self.x11.get(b"XKeysymToKeycode").unwrap();
            let press: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_uint, c_int, c_ulong) -> c_int> = self.test.get(b"XTestFakeKeyEvent").unwrap();
            let code = code(self.screen, key.into_glib().into());
            press(self.screen, code.into(), 1, 0);
            press(self.screen, code.into(), 0, 0);
        }
        self.send();
    }

    /// Pulsa en `from` y pasa por los demás sitios.
    pub fn drag(&self, from: (i32, i32), to: &[(i32, i32)]) {
        self.go(from);
        self.button(true);
        to.iter().for_each(|at| self.go(*at));
    }
}

pub fn wait(ms: u64) {
    let end = glib::monotonic_time() + ms as i64 * 1000;
    while glib::monotonic_time() < end {
        if !glib::MainContext::default().iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
