//! Los símbolos que no están en el teclado, por grupos, y los emoji de GTK.
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::i18n::text;

/// Cuántos de los últimos usados se enseñan.
const RECENT: usize = 10;

fn groups() -> [(&'static str, &'static str); 6] {
    [
        (text("Punctuation"), "«»“”‘’„‹›—–…·•¡¿§¶†‡′″‰©®™ªº№"),
        (text("Currency"), "€£$¥¢₿₹₽₩₺"),
        (text("Mathematics"), "±×÷−≈≠≤≥∞√∑∏∫∂∆∇∈∉∩∪⊂⊃∀∃∴½¼¾⅓⅔¹²³°µ"),
        (text("Arrows"), "←→↑↓↔↕⇐⇒⇑⇓⇔↩↪↳"),
        (text("Greek Letters"), "αβγδεζηθικλμνξοπρστυφχψωΓΔΘΛΞΠΣΦΨΩ"),
        (text("Shapes and Marks"), "✓✗☐☑☒★☆■□▪▫●○◆◇▲△▼▽♠♣♥♦♪♫"),
    ]
}

/// Los últimos usados después de elegir `chosen`, del más nuevo al más antiguo. La app los guarda.
pub fn remember(recent: &[String], chosen: &str) -> Vec<String> {
    let mut now = vec![chosen.to_string()];
    now.extend(recent.iter().filter(|s| *s != chosen).cloned());
    now.truncate(RECENT);
    now
}

/// Abre el diálogo «Símbolos y emoji». Al elegir uno se cierra y llega a `chosen`.
pub fn show(parent: &impl IsA<gtk::Widget>, recent: &[String], chosen: impl Fn(&str) + 'static) -> adw::Dialog {
    let dialog = adw::Dialog::builder().title(text("Symbols and Emoji")).content_height(560).build();
    let choose: Rc<dyn Fn(&str)> = Rc::new(glib::clone!(
        #[weak]
        dialog,
        move |symbol: &str| {
            dialog.close();
            chosen(symbol);
        }
    ));
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(12).margin_bottom(18).margin_start(18).margin_end(18).build();
    let fixed = groups().map(|(title, symbols)| (title, symbols.chars().map(String::from).collect::<Vec<_>>()));
    let recent = (!recent.is_empty()).then(|| (text("Recently Used"), recent.to_vec()));
    // Todos los botones, igual de anchos: así los grupos tienen las mismas columnas, nueve o las que quepan.
    let widths = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    for (title, symbols) in recent.into_iter().chain(fixed) {
        content.append(&gtk::Label::builder().label(title).xalign(0.0).margin_top(6).css_classes(["heading"]).build());
        let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(4).max_children_per_line(9).build();
        flow.update_property(&[gtk::accessible::Property::Label(title)]);
        for symbol in symbols {
            let button = gtk::Button::builder().label(&symbol).css_classes(["flat"]).build();
            widths.add_widget(&button);
            let choose = choose.clone();
            button.connect_clicked(move |_| choose(&symbol));
            // El teclado va al botón, no a su hueco.
            flow.append(&gtk::FlowBoxChild::builder().focusable(false).child(&button).build());
        }
        content.append(&flow);
    }
    dialog.set_content_width(content.measure(gtk::Orientation::Horizontal, -1).1);
    let emoji = gtk::EmojiChooser::new();
    emoji.connect_emoji_picked(move |_, symbol| choose(symbol));
    let header = adw::HeaderBar::new();
    header.pack_start(&gtk::MenuButton::builder().label(text("Emoji")).popover(&emoji).build());
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&content).build()));
    dialog.set_child(Some(&view));
    dialog.present(Some(parent));
    dialog
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_last_used_come_first_and_only_once() {
        let recent = ["²", "€"].map(String::from);
        assert_eq!(super::remember(&recent, "€"), ["€", "²"]);
        let many: Vec<String> = ('a'..='z').map(String::from).collect();
        assert_eq!(super::remember(&many, "°").len(), super::RECENT);
    }
}
