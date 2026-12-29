#![allow(dead_code)]
use std::{cell::Cell, rc::Rc};

use gtk::{glib, prelude::*};

pub fn settle() {
    let done = Rc::new(Cell::new(false));
    let end = done.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || end.set(true));
    while !done.get() {
        glib::MainContext::default().iteration(true);
    }
}

pub fn find(root: &gtk::Widget, test: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if test(root) {
        return Some(root.clone());
    }
    std::iter::successors(root.first_child(), |w| w.next_sibling()).find_map(|w| find(&w, test))
}

/// El botón cuyo primer texto es `text`.
pub fn button(root: &impl IsA<gtk::Widget>, text: &str) -> Option<gtk::Button> {
    let label = |w: &gtk::Widget| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.label() == text);
    find(root.upcast_ref(), &|w| w.is::<gtk::Button>() && find(w, &label).is_some()).and_downcast()
}
