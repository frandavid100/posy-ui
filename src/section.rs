//! El nombre de una sección encima de sus miniaturas, en el panel de páginas o diapositivas. Ocupa lo
//! mismo que una miniatura: empieza donde ella y, si no cabe, se corta y se lee entero en su rótulo.
use adw::prelude::*;
use gtk::gio;

use crate::style;

/// Lo que el botón sobresale de la miniatura por cada lado. Solo se ve al pasar el ratón.
pub const PADDING: i32 = 8;

pub struct SectionName {
    /// Va centrado con las miniaturas, o empieza `PADDING` píxeles antes que ellas.
    pub root: adw::Clamp,
    /// Para darle el foco o abrir su menú.
    pub button: gtk::MenuButton,
}

impl SectionName {
    /// `spoken` es lo que dice el lector de pantalla y `width`, el ancho de sus miniaturas. `menu` se
    /// llama cada vez que se abre, así que crear muchos nombres cuesta poco.
    pub fn new(name: &str, spoken: &str, width: i32, menu: impl Fn(&gtk::MenuButton) -> gio::Menu + 'static) -> Self {
        style::install();
        let label = gtk::Label::builder().label(name).ellipsize(gtk::pango::EllipsizeMode::End).xalign(0.0).build();
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.append(&label);
        content.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
        let button = gtk::MenuButton::builder().child(&content).css_classes(["flat", "posy-section-name"]).halign(gtk::Align::Start).has_tooltip(true).build();
        button.update_property(&[gtk::accessible::Property::Label(spoken)]);
        // El rótulo, solo si está cortado y sin el menú encima.
        button.connect_query_tooltip(move |button, _, _, _, tip| {
            let cut = label.layout().is_ellipsized() && !button.is_active();
            tip.set_text(cut.then(|| label.text()).as_deref());
            cut
        });
        button.set_create_popup_func(move |button| {
            button.set_menu_model(Some(&menu(button)));
            if let Some(popover) = button.popover().and_downcast::<gtk::Popover>() {
                popover.set_halign(gtk::Align::Start);
                popover.set_has_arrow(false);
            }
        });
        // En píxeles, como las miniaturas: no crece con el tamaño de la letra.
        let root = adw::Clamp::builder().unit(adw::LengthUnit::Px).child(&button).build();
        let this = Self { root, button };
        this.set_width(width);
        this
    }

    /// Si cambia el ancho de las miniaturas.
    pub fn set_width(&self, width: i32) {
        self.root.set_maximum_size(width + 2 * PADDING);
        self.root.set_tightening_threshold(width + 2 * PADDING);
    }
}
