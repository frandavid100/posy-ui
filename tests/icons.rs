use gtk::prelude::*;
use posy_ui::icons;

#[test]
fn icons() {
    gtk::init().unwrap();
    icons::install();
    icons::install();
    let theme = gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap());
    let all = [
        icons::TEXT,
        icons::FONT_SIZE,
        icons::FILL,
        icons::TABLE,
        icons::MERGE,
        icons::IMAGE_POSITION,
        icons::CHART,
        icons::SHAPE,
        icons::LINK,
        icons::ALIGN_TOP,
        icons::ALIGN_MIDDLE,
        icons::ALIGN_BOTTOM,
        icons::COMMENT,
        icons::NAVIGATION,
        icons::SEARCH_OPTIONS,
        icons::UNSAVED,
    ];
    for name in all {
        let icon = theme.lookup_icon(name, &[], 16, 2, gtk::TextDirection::Ltr, gtk::IconLookupFlags::empty());
        let file = icon.file().map(|f| f.uri().to_string()).unwrap_or_default();
        assert!(file.starts_with("resource:///io/github/frandavid100/posy/"), "{name}: {file}");
        assert!(icon.is_symbolic(), "{name} cambia de color con el tema");
    }
}
