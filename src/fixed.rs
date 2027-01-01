//! La barra de abajo del panel, cuando un botón ocupa dos líneas.
//!
//! `AdwToolbarView` pregunta el alto de su barra sin decir el ancho, y le daba el de una línea: las
//! pestañas se salían por abajo. Aquí se contesta con el ancho que tiene el panel.
use std::cell::Cell;

use gtk::{glib, prelude::*, subclass::prelude::*};

/// El ancho que le dan las tres apps.
const WIDTH: i32 = 240;

pub(crate) fn bar(child: &impl IsA<gtk::Widget>) -> gtk::Box {
    let root = gtk::Box::builder().layout_manager(&glib::Object::new::<Fixed>()).build();
    root.append(child);
    root
}

glib::wrapper! {
    pub struct Fixed(ObjectSubclass<Layout>) @extends gtk::LayoutManager;
}

pub struct Layout {
    width: Cell<i32>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { width: Cell::new(WIDTH) }
    }
}

#[glib::object_subclass]
impl ObjectSubclass for Layout {
    const NAME: &'static str = "PosyFixedLayout";
    type Type = Fixed;
    type ParentType = gtk::LayoutManager;
}

impl ObjectImpl for Layout {}

impl LayoutManagerImpl for Layout {
    fn request_mode(&self, _: &gtk::Widget) -> gtk::SizeRequestMode {
        gtk::SizeRequestMode::ConstantSize
    }

    fn measure(&self, root: &gtk::Widget, orientation: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
        let Some(child) = root.first_child() else { return (0, 0, -1, -1) };
        let (least, natural, ..) = child.measure(gtk::Orientation::Horizontal, -1);
        if orientation == gtk::Orientation::Horizontal {
            return (least, natural, -1, -1);
        }
        let width = if size < 0 { self.width.get() } else { size };
        let (least, natural, ..) = child.measure(orientation, width.max(least));
        (least, natural, -1, -1)
    }

    fn allocate(&self, root: &gtk::Widget, width: i32, height: i32, baseline: i32) {
        if let Some(child) = root.first_child() {
            child.allocate(width, height, baseline, None);
        }
        if self.width.replace(width) != width {
            // Mientras se reparte el sitio no se puede pedir otro.
            let root = root.downgrade();
            glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(root) = root.upgrade() {
                    root.queue_resize();
                }
                glib::ControlFlow::Break
            });
        }
    }
}
