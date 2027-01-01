//! «Asistente de IA»: el servicio, la clave y el modelo. Con la función `ai` de Cargo.
//!
//! Lo que se ve es lo que hay: cada cambio vale en el momento, y mientras falte algo el asistente está
//! apagado. La clave va al llavero; la app solo guarda `Account::save`.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use gtk::{gio, glib};
use posy_ai::{Account, Error, Key, Model, Service, keys, models, preferred};

use crate::{
    conversation::{name, problem},
    i18n::{fill, text},
};

type Changed = Box<dyn Fn(Option<Account>)>;

struct State {
    dialog: glib::WeakRef<adw::PreferencesDialog>,
    app: String,
    label: String,
    /// La dirección de «Otro» puede estar a medio escribir: solo vale al confirmarla.
    account: RefCell<Option<Account>>,
    /// Lo último que se contó a la app.
    told: RefCell<Option<Account>>,
    models: RefCell<Vec<Model>>,
    about: adw::PreferencesGroup,
    address: adw::EntryRow,
    key: adw::PasswordEntryRow,
    model: adw::ComboRow,
    written: adw::EntryRow,
    again: gtk::Button,
    get: adw::ActionRow,
    /// Aparece bajo la clave si el llavero no la guarda.
    lost: adw::ActionRow,
    /// No hay llavero: la clave dura hasta cerrar la app.
    forgets: Cell<bool>,
    /// Se está rellenando desde aquí, y no lo cambia el usuario.
    filling: Cell<bool>,
    /// Lo que llegue de una consulta anterior no cuenta.
    turn: Cell<usize>,
    changed: Changed,
}

/// Abre la ventana. `app` es el identificador de la app; `label`, el nombre que se verá en el llavero, como
/// «Stem», y `changed` recibe cada cambio: `None` es apagado.
pub fn show(parent: &impl IsA<gtk::Widget>, app: &str, label: &str, account: Option<Account>, changed: impl Fn(Option<Account>) + 'static) -> adw::PreferencesDialog {
    let services = [text("None"), "Anthropic (Claude)", "Google (Gemini)", "Mistral", "OpenAI (ChatGPT)", text("On This Computer (Ollama)"), text("Other")];
    let service = adw::ComboRow::builder().title(text("Service")).model(&gtk::StringList::new(&services)).build();
    let first =
        adw::PreferencesGroup::builder().description(text("With an AI service you can ask about the document and request changes. Until you choose one, nothing is sent.")).build();
    first.add(&service);

    let model = adw::ComboRow::builder().title(text("Model")).expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")).build();
    let again = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(text("Try Again")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    model.add_suffix(&again);
    let get = adw::ActionRow::builder().title(text("Get a Key")).activatable(true).build();
    get.add_suffix(&gtk::Image::from_icon_name("adw-external-link-symbolic"));
    let lost = adw::ActionRow::builder()
        .title(text("The key could not be saved"))
        .subtitle(text("The system keyring does not accept it. You will have to write it again next time."))
        .visible(false)
        .build();
    lost.add_prefix(&gtk::Image::builder().icon_name("dialog-warning-symbolic").css_classes(["warning"]).build());
    let dialog = adw::PreferencesDialog::builder().title(text("AI Assistant")).content_width(480).build();
    let state = Rc::new(State {
        dialog: dialog.downgrade(),
        app: app.into(),
        label: label.into(),
        account: RefCell::new(account.clone()),
        told: RefCell::new(account.clone()),
        models: RefCell::default(),
        about: adw::PreferencesGroup::new(),
        address: adw::EntryRow::builder().title(text("Address")).input_purpose(gtk::InputPurpose::Url).show_apply_button(true).build(),
        key: adw::PasswordEntryRow::builder().title(text("API Key")).show_apply_button(true).build(),
        model,
        written: adw::EntryRow::builder().title(text("Model")).show_apply_button(true).build(),
        again,
        get,
        lost,
        forgets: Cell::default(),
        filling: Cell::default(),
        turn: Cell::default(),
        changed: Box::new(changed),
    });
    for row in
        [state.address.upcast_ref::<gtk::Widget>(), state.key.upcast_ref(), state.lost.upcast_ref(), state.model.upcast_ref(), state.written.upcast_ref(), state.get.upcast_ref()]
    {
        state.about.add(row);
    }
    let page = adw::PreferencesPage::new();
    page.add(&first);
    page.add(&state.about);
    dialog.add(&page);

    service.set_selected(account.as_ref().and_then(|a| Service::ALL.iter().position(|s| *s == a.service)).map_or(0, |at| at as u32 + 1));
    state.fill();
    state.look();
    state.connect(&service, &dialog);
    dialog.present(Some(parent));
    dialog
}

/// La cuenta que se guardó con `Account::save`, con su clave. `None` si la IA está apagada.
///
/// Si el llavero no la da, la cuenta llega sin ella: el asistente sigue a la vista y dirá qué falta.
pub fn restore(app: &str, saved: &str, run: impl FnOnce(Option<Account>) + 'static) {
    let Some(account) = Account::load(saved) else { return run(None) };
    let (app, service) = (app.to_string(), account.service);
    glib::spawn_future_local(async move {
        let key = if service == Service::Ollama {
            None
        } else {
            gio::spawn_blocking(move || keys::load(&app, service)).await.ok().and_then(|found| found.inspect_err(warn).ok()).flatten()
        };
        run(Some(account.key(key)));
    });
}

/// Para quien lo mire en el registro del sistema. Nunca lleva la clave.
fn warn(error: &keys::Error) {
    glib::g_warning!("posy-ui", "The keyring does not keep the key of the assistant: {error}");
}

impl State {
    fn connect(self: &Rc<Self>, service: &adw::ComboRow, dialog: &adw::PreferencesDialog) {
        // La ventana lo mantiene vivo hasta cerrarse.
        let state = self.clone();
        service.connect_selected_notify(move |row| {
            let chosen = (row.selected() as usize).checked_sub(1).and_then(|at| Service::ALL.get(at).copied());
            state.choose(chosen);
        });
        let weak = || Rc::downgrade(self);
        let state = weak();
        self.key.connect_apply(move |_| state.upgrade().iter().for_each(State::set_key));
        let state = weak();
        self.address.connect_apply(move |_| state.upgrade().iter().for_each(State::set_address));
        let state = weak();
        self.written.connect_apply(move |_| state.upgrade().iter().for_each(State::set_written));
        let state = weak();
        self.again.connect_clicked(move |_| state.upgrade().iter().for_each(State::look));
        let state = weak();
        self.model.connect_selected_notify(move |row| {
            let Some(state) = state.upgrade().filter(|state| !state.filling.get()) else { return };
            let id = state.models.borrow().get(row.selected() as usize).map(|model| model.id.clone());
            if let Some(id) = id {
                state.set_model(&id);
                state.describe();
            }
        });
        let state = weak();
        self.get.connect_activated(move |row| {
            let page = state.upgrade().and_then(|state| state.account.borrow().as_ref()?.service.key_page());
            if let Some(page) = page {
                gtk::UriLauncher::new(page).launch(row.root().and_downcast::<gtk::Window>().as_ref(), gio::Cancellable::NONE, |_| {});
            }
        });
        // Una clave pegada sin confirmar se perdería al cerrar.
        let state = weak();
        dialog.connect_closed(move |_| {
            let Some(state) = state.upgrade() else { return };
            if state.address.is_visible() {
                state.set_address();
            }
            if state.key.is_visible() {
                state.set_key();
            }
            if state.written.is_visible() {
                state.set_written();
            }
        });
    }

    fn choose(self: &Rc<Self>, service: Option<Service>) {
        if self.account.borrow().as_ref().map(|a| a.service) == service {
            return;
        }
        self.turn.set(self.turn.get() + 1);
        self.account.replace(service.map(Account::new));
        self.models.take();
        self.forgets.set(false);
        self.fill();
        self.tell();
        let Some(service) = service else { return };
        if service == Service::Ollama {
            return self.look();
        }
        // La que se puso otra vez para este servicio.
        let (state, app, turn) = (self.clone(), self.app.clone(), self.turn.get());
        glib::spawn_future_local(async move {
            let found = gio::spawn_blocking(move || keys::load(&app, service)).await;
            if state.turn.get() != turn {
                return;
            }
            // Si ya ha empezado a escribir una, es la que vale.
            if let Ok(Ok(Some(key))) = found
                && state.key.text().is_empty()
            {
                state.key.set_text(key.reveal());
                state.change(|account| account.key = Some(key));
                state.look();
            }
        });
    }

    fn change(&self, run: impl FnOnce(&mut Account)) {
        if let Some(account) = self.account.borrow_mut().as_mut() {
            run(account);
        }
        self.tell();
    }

    /// Solo cuenta lo que ya se puede usar.
    fn tell(&self) {
        let now = self.account.borrow().clone().filter(Account::is_ready);
        if *self.told.borrow() != now {
            self.told.replace(now.clone());
            (self.changed)(now);
        }
    }

    fn set_key(self: &Rc<Self>) {
        let Some(account) = self.account.borrow().clone() else { return };
        let key = Key::new(&self.key.text());
        if account.key == key {
            return;
        }
        self.change(|account| account.key = key.clone());
        let (state, app, service, turn) = (self.clone(), self.app.clone(), account.service, self.turn.get());
        let label = format!("{} · {}", self.label, if service == Service::Other { text("Other") } else { service.name() });
        glib::spawn_future_local(async move {
            let saved = gio::spawn_blocking(move || match key {
                // Algún llavero dice que sí y luego no la tiene: se comprueba antes de prometerlo.
                Some(key) => {
                    let kept = keys::save(&app, service, &key, &label).and_then(|()| keys::load(&app, service));
                    match kept.inspect_err(warn)? {
                        Some(found) if found == key => Ok(()),
                        _ => Err(keys::Error::Missing).inspect_err(warn),
                    }
                }
                None => keys::delete(&app, service),
            });
            let failed = !matches!(saved.await, Ok(Ok(())));
            if state.account.borrow().as_ref().is_some_and(|a| a.service == service) && state.turn.get() >= turn {
                state.forgets.set(failed);
                state.describe();
            }
        });
        self.look();
    }

    fn set_address(self: &Rc<Self>) {
        let Some(account) = self.account.borrow().clone() else { return };
        let base = account.clone().base(&self.address.text()).base;
        if base != account.base {
            self.change(|account| account.base = base);
            self.look();
        }
    }

    fn set_written(self: &Rc<Self>) {
        let id = self.written.text();
        self.set_model(id.trim());
    }

    fn set_model(&self, id: &str) {
        self.change(|account| account.model = id.into());
    }

    /// Pone cada fila según el servicio.
    fn fill(&self) {
        let account = self.account.borrow().clone();
        self.about.set_visible(account.is_some());
        if let Some(dialog) = self.dialog.upgrade() {
            // Cada servicio tiene sus filas.
            dialog.set_content_height(match account.as_ref().map(|account| account.service) {
                None => 230,
                Some(Service::Ollama) => 340,
                Some(_) => 480,
            });
        }
        let Some(account) = account else { return };
        let other = account.service == Service::Other;
        self.address.set_visible(other);
        self.address.set_text(if other { &account.base } else { "" });
        self.key.set_visible(account.service != Service::Ollama);
        self.key.set_text(account.key.as_ref().map_or("", Key::reveal));
        self.key.set_title(if other { text("API Key, If It Needs One") } else { text("API Key") });
        self.written.set_text(&account.model);
        let page = account.service.key_page().and_then(|page| page.split("://").nth(1)?.split('/').next());
        self.get.set_visible(page.is_some());
        self.get.set_subtitle(page.unwrap_or_default());
        self.show_models(None);
        self.describe();
    }

    fn describe(&self) {
        let Some(account) = self.account.borrow().clone() else { return };
        let mut said = if account.stays_here() {
            let ollama = account.service == Service::Ollama;
            String::from(if ollama { text("Everything stays on this computer. Ollama must be installed and open.") } else { text("Everything stays on this computer.") })
        } else if account.base.is_empty() {
            text("Write the address of a service that understands the OpenAI format.").into()
        } else {
            fill(text("What you write and the part of the document you choose are sent to {service}."), &[("service", &name(&account))])
        };
        let forgets = self.forgets.get() && account.key.is_some();
        if forgets != self.lost.is_visible() {
            self.lost.set_visible(forgets);
            if let Some(dialog) = self.dialog.upgrade().filter(|_| account.service != Service::Ollama) {
                dialog.set_content_height(if forgets { 510 } else { 480 });
            }
        }
        if !forgets && account.service != Service::Ollama {
            said += " ";
            said += text("The key is saved in the system keyring, not in your documents.");
        }
        self.about.set_description(Some(&said));
    }

    /// Pregunta los modelos, que sirve también para comprobar la clave.
    fn look(self: &Rc<Self>) {
        self.turn.set(self.turn.get() + 1);
        let Some(account) = self.account.borrow().clone() else { return };
        self.key.remove_css_class("error");
        self.describe();
        if account.base.is_empty() || (account.key.is_none() && account.service.needs_key()) {
            self.models.take();
            return self.show_models(None);
        }
        self.show_models(Some(text("Checking…")));
        self.again.set_visible(false);
        let (state, turn) = (self.clone(), self.turn.get());
        glib::spawn_future_local(async move {
            let asked = account.clone();
            let found = gio::spawn_blocking(move || models(&asked)).await.unwrap_or(Err(Error::Broken));
            if state.turn.get() != turn {
                return;
            }
            match found {
                Ok(list) if list.is_empty() => state.show_models(Some(&fill(text("{service} has no models yet."), &[("service", &name(&account))]))),
                Ok(list) => {
                    // El que estaba elegido, aunque ya no salga en la lista.
                    let chosen = if account.model.is_empty() { preferred(account.service, &list).map(|model| model.id.clone()) } else { None };
                    state.models.replace(list);
                    if let Some(id) = chosen {
                        state.set_model(&id);
                    }
                    state.show_models(None);
                    state.describe();
                    state.again.set_visible(false);
                }
                Err(error) => {
                    if error == Error::Key {
                        state.key.add_css_class("error");
                    }
                    let said = match error {
                        // Los de siempre mandan a esta ventana, y ya está aquí.
                        Error::Key => fill(text("{service} does not accept this key."), &[("service", &name(&account))]),
                        Error::Model => fill(text("{service} does not give a list of models."), &[("service", &name(&account))]),
                        error => problem(&error, &account),
                    };
                    state.show_models(Some(&said));
                }
            }
        });
    }

    fn show_models(&self, note: Option<&str>) {
        let Some(account) = self.account.borrow().clone() else { return };
        let mut models = self.models.borrow_mut();
        if !account.model.is_empty() && !models.iter().any(|model| model.id == account.model) {
            models.insert(0, Model { id: account.model.clone(), name: account.model.clone() });
        }
        let names: Vec<&str> = models.iter().map(|model| model.name.as_str()).collect();
        self.filling.set(true);
        self.model.set_model(Some(&gtk::StringList::new(&names)));
        self.model.set_selected(models.iter().position(|model| model.id == account.model).map_or(gtk::INVALID_LIST_POSITION, |at| at as u32));
        self.filling.set(false);
        self.model.set_enable_search(names.len() > 10);
        self.model.set_subtitle(&glib::markup_escape_text(note.unwrap_or_default()));
        self.model.set_sensitive(!names.is_empty() || note.is_some());
        self.again.set_visible(note.is_some());
        // Hay servicios que no dan la lista: el modelo se escribe.
        let write = account.service == Service::Other && (names.is_empty() || note.is_some() && names.len() == 1);
        self.written.set_visible(write);
        self.model.set_visible(!write || note.is_some());
    }
}
