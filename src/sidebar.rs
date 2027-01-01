//! El panel lateral: Inicio en un documento vacío, Navegación, Revisión y la búsqueda.
//!
//! Abajo quedan fijas las pestañas Navegación y Revisión; en Inicio, el botón de las plantillas.
//! Lo que se elige arriba se desplaza con su contenido.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::glib;

use crate::{access, i18n::text, icons, outline::Outline, review::Review, start::Start, style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Documentos por recuperar y plantillas.
    Start,
    /// Las hojas o las diapositivas.
    Pages,
    Outline,
    Review,
    /// Solo con el asistente puesto: ver [`Sidebar::set_assistant`].
    Assistant,
    Search,
}

pub struct Sidebar {
    pub root: adw::ToolbarView,
    /// Para poner los botones de la app: buscar a la izquierda y el menú principal a la derecha.
    pub header: adw::HeaderBar,
    pub start: Start,
    pub outline: Outline,
    pub review: Review,
    state: Rc<State>,
}

type Changed = RefCell<Vec<Rc<dyn Fn(View)>>>;

struct State {
    stack: gtk::Stack,
    title: gtk::Label,
    choice: gtk::DropDown,
    /// Navegación, Revisión y Asistente.
    tabs: [gtk::ToggleButton; 3],
    footer: gtk::Stack,
    add: gtk::Box,
    compare: gtk::Box,
    pages: gtk::Box,
    search: gtk::Box,
    assistant: gtk::Box,
    /// Hojas, Estructura o Revisión: lo que se ve cuando no hay Inicio ni búsqueda.
    main: Cell<View>,
    /// La última de las dos vistas de Navegación.
    navigation: Cell<View>,
    starting: Cell<bool>,
    searching: Cell<bool>,
    shown: Cell<View>,
    changed: Changed,
}

impl Sidebar {
    /// `pages` es el nombre de las miniaturas, ya traducido: «Hojas» o «Diapositivas».
    pub fn new(pages: &str) -> Self {
        style::install();
        let title = gtk::Label::builder().css_classes(["title"]).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        // Si los botones de la ventana van a este lado, como en Mac, el título no cabe con ellos y se
        // quita: el contenido y las pestañas ya dicen qué se ve.
        if let Some(settings) = gtk::Settings::default() {
            let fits = |_: &glib::Binding, layout: Option<String>| Some(!layout.is_some_and(|layout| buttons_at_start(&layout)));
            settings.bind_property("gtk-decoration-layout", &title, "visible").transform_to(fits).sync_create().build();
        }
        let start = Start::new();
        let outline = Outline::new();
        let review = Review::new();

        let choice = gtk::DropDown::from_strings(&[pages, text("Structure")]);
        let column = || gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (thumbnails, search, assistant) = (column(), column(), column());
        let pages_page = column();
        pages_page.append(&chooser(&choice));
        pages_page.append(&thumbnails);
        let outline_page = column();
        // Un desplegable por vista: mover uno abierto de sitio le quitaría el foco.
        let second = gtk::DropDown::new(choice.model(), None::<gtk::Expression>);
        choice.bind_property("selected", &second, "selected").bidirectional().sync_create().build();
        outline_page.append(&chooser(&second));
        outline_page.append(&outline.root);

        let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(180).vexpand(true).build();
        stack.add_named(&scroll(&start.root), Some("start"));
        stack.add_named(&scroll(&pages_page), Some("pages"));
        stack.add_named(&scroll(&outline_page), Some("outline"));
        stack.add_named(&scroll(&review.root), Some("review"));
        stack.add_named(&assistant, Some("assistant"));
        stack.add_named(&search, Some("search"));

        let tab = |icon: &str, name: &str| {
            let tab = gtk::ToggleButton::builder().icon_name(icon).tooltip_text(name).hexpand(true).css_classes(["flat"]).build();
            tab.update_property(&[gtk::accessible::Property::Label(name)]);
            tab
        };
        let tabs = [tab(icons::NAVIGATION, text("Navigation")), tab("document-edit-symbolic", text("Review")), tab(icons::ASSISTANT, text("Assistant"))];
        tabs[1].set_group(Some(&tabs[0]));
        tabs[2].set_group(Some(&tabs[0]));
        tabs[2].set_visible(false);
        let row = gtk::Box::builder().spacing(6).homogeneous(true).css_classes(["posy-tabs"]).build();
        tabs.iter().for_each(|tab| row.append(tab));
        let add = gtk::Box::builder().css_classes(["posy-add"]).visible(false).build();
        let navigation = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::End).build();
        // La ranura de la vista: añadir en las miniaturas y comparar en Revisión.
        let compare = gtk::Box::builder().visible(false).build();
        review.footer.set_hexpand(true);
        compare.append(&review.footer);
        navigation.append(&add);
        navigation.append(&compare);
        navigation.append(&row);
        let footer = gtk::Stack::builder().vhomogeneous(false).build();
        footer.add_named(&navigation, Some("navigation"));
        footer.add_named(&start.footer, Some("start"));

        let root = adw::ToolbarView::builder().content(&stack).build();
        root.add_top_bar(&header);
        root.add_bottom_bar(&footer);

        let state = Rc::new(State {
            stack,
            title,
            choice,
            tabs,
            footer,
            add,
            compare,
            pages: thumbnails,
            search,
            assistant,
            main: Cell::new(View::Pages),
            navigation: Cell::new(View::Pages),
            starting: Cell::default(),
            searching: Cell::default(),
            shown: Cell::new(View::Pages),
            changed: RefCell::default(),
        });
        // `clicked` y no `toggled`: pulsar la pestaña que ya está puesta también sale de la búsqueda.
        for (tab, view) in state.tabs.iter().zip([None, Some(View::Review), Some(View::Assistant)]) {
            tab.connect_clicked(glib::clone!(
                #[weak]
                state,
                move |_| state.show(view.unwrap_or(state.navigation.get()))
            ));
        }
        state.choice.connect_selected_notify(glib::clone!(
            #[weak]
            state,
            move |choice| {
                let view = if choice.selected() == 0 { View::Pages } else { View::Outline };
                if state.navigation.get() != view {
                    state.show(view);
                    // El desplegable usado se ha quedado en la otra vista.
                    if let Some(page) = state.stack.visible_child() {
                        page.child_focus(gtk::DirectionType::TabForward);
                    }
                }
            }
        ));
        state.sync();
        Self { root, header, start, outline, review, state }
    }

    /// La lista de miniaturas. El panel la desplaza: no hace falta otra zona de desplazamiento.
    pub fn set_pages(&self, list: &impl IsA<gtk::Widget>) {
        if let Some(list) = list.dynamic_cast_ref::<gtk::ListBox>() {
            access::one_stop(list);
        }
        fill(&self.state.pages, list);
    }

    /// El botón de «Hoja nueva» o «Nueva diapositiva»: solo se ve con las miniaturas.
    pub fn set_add(&self, button: &impl IsA<gtk::Widget>) {
        button.set_hexpand(true);
        fill(&self.state.add, button);
        self.state.sync();
    }

    pub fn set_search(&self, search: &impl IsA<gtk::Widget>) {
        search.set_vexpand(true);
        fill(&self.state.search, search);
    }

    /// La pestaña del asistente. Con `None` se quita, y no queda rastro de él en el panel.
    pub fn set_assistant(&self, assistant: Option<&gtk::Widget>) {
        let state = &self.state;
        while let Some(old) = state.assistant.first_child() {
            state.assistant.remove(&old);
        }
        if let Some(assistant) = assistant {
            assistant.set_vexpand(true);
            state.assistant.append(assistant);
        } else if state.main.get() == View::Assistant {
            state.main.set(state.navigation.get());
        }
        state.tabs[2].set_visible(assistant.is_some());
        state.sync();
    }

    pub fn view(&self) -> View {
        self.state.shown.get()
    }

    pub fn show(&self, view: View) {
        self.state.show(view);
    }

    /// Abre Revisión en la tarjeta de ese hallazgo y le da el foco, como al pulsar un comentario en
    /// el documento. Si el filtro la esconde, lo cambia. Devuelve `false` si no está en la lista.
    pub fn reveal(&self, id: &str) -> bool {
        // Primero la vista: al abrirse, la app puede llenar la lista.
        self.state.show(View::Review);
        self.review.reveal(id)
    }

    /// Pone Inicio o lo quita. Al quitarlo vuelve lo que había antes, y no toca la búsqueda.
    pub fn set_starting(&self, on: bool) {
        self.state.starting.set(on);
        self.state.sync();
    }

    pub fn set_searching(&self, on: bool) {
        self.state.searching.set(on);
        self.state.sync();
    }

    /// Avisa cuando cambia lo que se ve, para llenar esa vista o soltar el botón de buscar.
    pub fn connect_view(&self, run: impl Fn(View) + 'static) {
        self.state.changed.borrow_mut().push(Rc::new(run));
    }
}

impl State {
    fn show(&self, view: View) {
        if view == View::Assistant && self.assistant.first_child().is_none() {
            return;
        }
        self.searching.set(view == View::Search);
        match view {
            View::Search => {}
            View::Start => self.starting.set(true),
            _ => {
                self.starting.set(false);
                self.main.set(view);
                if matches!(view, View::Pages | View::Outline) {
                    self.navigation.set(view);
                }
            }
        }
        self.sync();
    }

    fn sync(&self) {
        let view = match (self.searching.get(), self.starting.get()) {
            (true, _) => View::Search,
            (_, true) => View::Start,
            _ => self.main.get(),
        };
        let (page, title) = match view {
            View::Start => ("start", "Start"),
            View::Pages => ("pages", "Navigation"),
            View::Outline => ("outline", "Navigation"),
            View::Review => ("review", "Review"),
            View::Assistant => ("assistant", "Assistant"),
            View::Search => ("search", "Search"),
        };
        self.stack.set_visible_child_name(page);
        self.title.set_label(text(title));
        self.footer.set_visible_child_name(if self.starting.get() { "start" } else { "navigation" });
        self.add.set_visible(view == View::Pages && self.add.first_child().is_some());
        self.compare.set_visible(view == View::Review);
        let tab = match self.main.get() {
            View::Review => 1,
            View::Assistant => 2,
            _ => 0,
        };
        self.tabs[tab].set_active(true);
        self.choice.set_selected((self.navigation.get() == View::Outline) as u32);
        if self.shown.replace(view) != view {
            // Copia: el aviso puede volver a cambiar la vista.
            let changed = self.changed.borrow().clone();
            changed.iter().for_each(|run| run(view));
        }
    }
}

/// Si cerrar, minimizar o maximizar van al principio de la cabecera: antes de los dos puntos. En Mac
/// siempre, porque los pone el sistema y GTK no lo refleja en `gtk-decoration-layout`.
fn buttons_at_start(layout: &str) -> bool {
    cfg!(target_os = "macos") || layout.split(':').next().is_some_and(|start| start.split(',').any(|button| ["close", "minimize", "maximize"].contains(&button.trim())))
}

fn chooser(choice: &gtk::DropDown) -> gtk::Box {
    choice.set_hexpand(true);
    choice.set_css_classes(&["flat", "posy-choice"]);
    choice.update_property(&[gtk::accessible::Property::Label(text("Navigation"))]);
    let row = gtk::Box::builder().css_classes(["posy-choices"]).build();
    row.append(choice);
    row
}

fn scroll(child: &gtk::Box) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().child(child).hscrollbar_policy(gtk::PolicyType::Never).build()
}

fn fill(place: &gtk::Box, child: &impl IsA<gtk::Widget>) {
    while let Some(old) = place.first_child() {
        place.remove(&old);
    }
    place.append(child);
}
