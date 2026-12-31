//! El archivo abierto, por si otro programa lo cambia: un aviso encima del documento, con
//! «Recargar», y la pregunta al guardar. Lo que haya hecho el otro no se pisa sin preguntar.
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, SystemTime},
};

use adw::prelude::*;
use gtk::{gio, glib};

use crate::{
    dialogs::{self, Losses},
    i18n::{fill, text},
};

/// Otro programa puede escribir en varios golpes: se espera a que pare.
const QUIET: Duration = Duration::from_millis(500);

/// Cómo estaba un archivo en un momento: su tamaño y su fecha, o que no estaba.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(Option<(u64, Option<SystemTime>)>);

impl Stamp {
    /// Se puede llamar desde cualquier hilo.
    pub fn of(path: &Path) -> Self {
        Self(path.metadata().ok().map(|m| (m.len(), m.modified().ok())))
    }

    /// ¿Hay ahora otro contenido? Si el archivo ya no está, no hay nada que pisar.
    pub fn changed(self, path: &Path) -> bool {
        self.now(path) == Now::Changed
    }

    fn now(self, path: &Path) -> Now {
        match Self::of(path) {
            Self(None) => Now::Gone,
            now if now == self => Now::Same,
            _ => Now::Changed,
        }
    }
}

/// Qué ha pasado con el archivo desde que se leyó o se guardó.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Now {
    #[default]
    Same,
    Changed,
    /// Movido o borrado, o su disco no está.
    Gone,
}

struct File {
    path: PathBuf,
    stamp: Stamp,
    monitor: Option<gio::FileMonitor>,
}

struct Inner {
    banner: adw::Banner,
    dirty: Box<dyn Fn() -> bool>,
    /// Lo que dice el aviso.
    told: Cell<Now>,
    file: RefCell<Option<File>>,
    /// Cuántas veces está guardando la app: lo que cambie entonces es suyo.
    saving: Cell<u32>,
    autosave: Cell<bool>,
    wait: RefCell<Option<glib::SourceId>>,
    /// La ventana, para mirar otra vez al volver a ella: no todas las carpetas avisan.
    window: RefCell<Option<(glib::WeakRef<gtk::Window>, glib::SignalHandlerId)>>,
}

/// Una por documento abierto.
pub struct FileWatch {
    /// El aviso. Va debajo de la cabecera y de las pestañas, encima del documento.
    pub root: adw::Banner,
    inner: Rc<Inner>,
}

/// Mientras existe, los cambios del archivo son de la app.
#[must_use]
pub struct Saving(Rc<Inner>);

impl Drop for Saving {
    fn drop(&mut self) {
        self.0.saving.set(self.0.saving.get() - 1);
        self.0.check();
    }
}

impl FileWatch {
    /// `dirty` dice si hay cambios sin guardar. `reload` vuelve a abrir el archivo en el mismo sitio y
    /// los descarta: si los hay, se pregunta antes. `save_copy` guarda con otro nombre.
    pub fn new(dirty: impl Fn() -> bool + 'static, reload: impl Fn() + 'static, save_copy: impl Fn() + 'static) -> Self {
        let banner = adw::Banner::builder().button_label(text("Reload")).use_markup(false).build();
        let inner = Rc::new(Inner {
            banner: banner.clone(),
            dirty: Box::new(dirty),
            told: Cell::default(),
            file: RefCell::default(),
            saving: Cell::new(0),
            autosave: Cell::new(false),
            wait: RefCell::default(),
            window: RefCell::default(),
        });
        let actions = Rc::new((reload, save_copy));
        let asking = Rc::new(Cell::new(false));
        let weak = Rc::downgrade(&inner);
        banner.connect_button_clicked(move |banner| {
            let Some(inner) = weak.upgrade() else { return };
            if inner.told.get() == Now::Gone {
                return actions.1();
            }
            if asking.replace(true) {
                return;
            }
            let (banner, actions, asking) = (banner.clone(), actions.clone(), asking.clone());
            glib::spawn_future_local(async move {
                let (reload, save_copy) = &*actions;
                let file = inner.path();
                let answer = if (inner.dirty)() { dialogs::ask_reload(&banner, &inner.name()).await } else { Losses::Overwrite };
                asking.set(false);
                // Mientras preguntaba se ha podido abrir o guardar otra cosa.
                if file.is_none() || file != inner.path() {
                    return;
                }
                match answer {
                    Losses::Overwrite => reload(),
                    Losses::Copy => save_copy(),
                    Losses::Cancel => {}
                }
            });
        });
        let weak = Rc::downgrade(&inner);
        banner.connect_root_notify(move |banner| {
            if let Some(inner) = weak.upgrade() {
                inner.enter(banner.root().and_downcast());
            }
        });
        Self { root: banner, inner }
    }

    /// El archivo del documento y cómo estaba: al abrirlo, justo ANTES de leerlo; al guardarlo, justo
    /// después. Quita el aviso. `None` si el documento todavía no está en ningún archivo.
    pub fn follow(&self, file: Option<(&Path, Stamp)>) {
        self.inner.follow(file);
    }

    /// ¿Lo ha cambiado otro programa? Mira el disco ahora. Con [`Self::set_autosave`], también si lo ha
    /// movido o borrado. Con `true`, el guardado automático no debe escribir; el aviso sale solo.
    pub fn changed(&self) -> bool {
        match self.inner.check() {
            Now::Same => false,
            Now::Changed => true,
            Now::Gone => self.inner.autosave.get(),
        }
    }

    /// Antes de guardar en `path`: si es el archivo abierto y otro programa lo ha cambiado, pregunta.
    /// `Overwrite`: se puede guardar. Si ya no está, se crea otra vez.
    pub async fn before_saving(&self, parent: &impl IsA<gtk::Widget>, path: &Path) -> Losses {
        if self.inner.path().as_deref() != Some(path) || self.inner.check() != Now::Changed {
            return Losses::Overwrite;
        }
        dialogs::ask_changed(parent, &self.inner.name()).await
    }

    /// Hay que tenerlo mientras se guarda, si se hace en otro hilo, y llamar a [`Self::follow`] antes
    /// de soltarlo. Así no salta el aviso por lo que escribe la propia app.
    pub fn saving(&self) -> Saving {
        self.inner.saving.set(self.inner.saving.get() + 1);
        Saving(self.inner.clone())
    }

    /// Si la app guarda sola, el aviso dice que eso se ha parado.
    pub fn set_autosave(&self, on: bool) {
        self.inner.autosave.set(on);
        self.inner.check();
    }
}

impl Drop for FileWatch {
    fn drop(&mut self) {
        self.inner.follow(None);
        self.inner.enter(None);
    }
}

impl Inner {
    fn path(&self) -> Option<PathBuf> {
        self.file.borrow().as_ref().map(|f| f.path.clone())
    }

    fn name(&self) -> String {
        self.path().as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn follow(self: &Rc<Self>, file: Option<(&Path, Stamp)>) {
        if let Some(wait) = self.wait.take() {
            wait.remove();
        }
        let mut old = self.file.take();
        let new = file.map(|(path, stamp)| {
            let same = old.take_if(|old| old.path == path);
            let monitor = same.map_or_else(|| self.monitor(path), |old| old.monitor);
            File { path: path.into(), stamp, monitor }
        });
        if let Some(monitor) = old.and_then(|old| old.monitor) {
            monitor.cancel();
        }
        self.file.replace(new);
        self.check();
    }

    fn monitor(self: &Rc<Self>, path: &Path) -> Option<gio::FileMonitor> {
        // Lo que cambia es el archivo de verdad, no el enlace.
        let real = path.canonicalize().unwrap_or_else(|_| path.into());
        let monitor = gio::File::for_path(real).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE).ok()?;
        let weak = Rc::downgrade(self);
        monitor.connect_changed(move |_, _, _, _| {
            if let Some(inner) = weak.upgrade() {
                inner.soon();
            }
        });
        Some(monitor)
    }

    fn soon(self: &Rc<Self>) {
        if let Some(wait) = self.wait.take() {
            wait.remove();
        }
        let weak = Rc::downgrade(self);
        let wait = glib::timeout_add_local_once(QUIET, move || {
            if let Some(inner) = weak.upgrade() {
                inner.wait.take();
                inner.check();
            }
        });
        self.wait.replace(Some(wait));
    }

    /// Mira el disco y pone o quita el aviso.
    fn check(&self) -> Now {
        if self.saving.get() > 0 {
            return self.told.get();
        }
        let now = self.file.borrow().as_ref().map_or(Now::Same, |f| f.stamp.now(&f.path));
        let autosave = self.autosave.get();
        let (title, button) = match now {
            Now::Changed if autosave => (text("Another program has changed this file. Automatic saving is paused.").into(), text("Reload")),
            Now::Changed => (text("Another program has changed this file").into(), text("Reload")),
            // Solo importa a quien cuenta con que se guarda solo: al guardar a mano se crea otra vez.
            Now::Gone if autosave && (self.dirty)() => {
                (fill(text("Your changes are not being saved: {e}"), &[("e", text("The file is no longer in its folder."))]), text("Save a Copy…"))
            }
            _ => {
                self.told.set(Now::Same);
                self.banner.set_revealed(false);
                return now;
            }
        };
        let new = !self.banner.is_revealed() || self.banner.title() != title;
        self.told.set(now);
        self.banner.set_title(&title);
        self.banner.set_button_label(Some(button));
        self.banner.set_revealed(true);
        if new && self.banner.is_mapped() {
            self.banner.announce(&title, gtk::AccessibleAnnouncementPriority::Medium);
        }
        now
    }

    fn enter(self: &Rc<Self>, window: Option<gtk::Window>) {
        if let Some((old, handler)) = self.window.take()
            && let Some(old) = old.upgrade()
        {
            old.disconnect(handler);
        }
        let Some(window) = window else { return };
        let weak = Rc::downgrade(self);
        let handler = window.connect_is_active_notify(move |window| {
            if let Some(inner) = weak.upgrade().filter(|_| window.is_active()) {
                inner.check();
            }
        });
        self.window.replace(Some((window.downgrade(), handler)));
    }
}
