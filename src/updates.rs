//! Actualizar la app desde dentro, solo en Mac, con Sparkle: https://sparkle-project.org
//!
//! `Sparkle.framework` va dentro del paquete de la app, y su `Info.plist` dice dónde está la lista de
//! versiones y con qué clave se firman. Si falta algo de eso, o fuera de Mac, no hay nada que ofrecer.
//! Sparkle dibuja sus ventanas, descarga, comprueba la firma y cambia la app. Para cerrarla usa el
//! camino normal, `app.quit`, así que la app pregunta por los cambios sin guardar.
use crate::i18n::text;

/// El actualizador. La app lo guarda mientras esté abierta.
#[derive(Clone)]
pub struct Updates(system::Controller);

impl Updates {
    /// Empieza a buscar versiones nuevas una vez al día. Hay que llamarla en `startup`, con GTK ya
    /// en marcha.
    pub fn start() -> Option<Self> {
        system::start().map(Self)
    }

    /// Busca ahora y enseña el resultado, también si no hay nada nuevo.
    pub fn check(&self) {
        self.0.check();
    }

    pub fn automatic(&self) -> bool {
        self.0.automatic()
    }

    /// Lo guarda Sparkle, en las preferencias de la app.
    pub fn set_automatic(&self, on: bool) {
        self.0.set_automatic(on);
    }

    /// El ajuste para la ventana de preferencias de la app.
    pub fn row(&self) -> adw::SwitchRow {
        let row = adw::SwitchRow::builder().title(text("Check for Updates Automatically")).active(self.automatic()).build();
        let updates = self.clone();
        row.connect_active_notify(move |row| updates.set_automatic(row.is_active()));
        row
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2::{
        msg_send,
        rc::{Allocated, Retained},
        runtime::{AnyClass, AnyObject, Bool},
    };
    use objc2_foundation::{NSBundle, NSString};

    #[derive(Clone)]
    pub struct Controller(Retained<AnyObject>);

    pub fn start() -> Option<Controller> {
        let app = NSBundle::mainBundle();
        for key in ["SUFeedURL", "SUPublicEDKey"] {
            app.objectForInfoDictionaryKey(&NSString::from_str(key))?;
        }
        let folder = app.privateFrameworksPath()?;
        let sparkle = NSBundle::bundleWithPath(&NSString::from_str(&format!("{folder}/Sparkle.framework")))?;
        // SAFETY: cargar el Sparkle que trae la propia app, en el hilo principal.
        if !unsafe { sparkle.load() } {
            return None;
        }
        let class = AnyClass::get(c"SPUStandardUpdaterController")?;
        let none: Option<&AnyObject> = None;
        // SAFETY: las firmas son las de SPUStandardUpdaterController.h.
        let controller = unsafe {
            let new: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![new, initWithStartingUpdater: Bool::YES, updaterDelegate: none, userDriverDelegate: none]
        };
        Some(Controller(controller))
    }

    impl Controller {
        // SAFETY de las tres: las firmas son las de SPUUpdater.h y GTK solo llama desde el hilo principal.
        fn updater(&self) -> Retained<AnyObject> {
            unsafe { msg_send![&*self.0, updater] }
        }

        pub fn check(&self) {
            unsafe { msg_send![&*self.updater(), checkForUpdates] }
        }

        pub fn automatic(&self) -> bool {
            unsafe { msg_send![&*self.updater(), automaticallyChecksForUpdates] }
        }

        pub fn set_automatic(&self, on: bool) {
            unsafe { msg_send![&*self.updater(), setAutomaticallyChecksForUpdates: on] }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    /// Fuera de Mac no llega a haber ninguno: allí actualiza la tienda.
    #[derive(Clone)]
    pub struct Controller;

    pub fn start() -> Option<Controller> {
        None
    }

    impl Controller {
        pub fn check(&self) {}

        pub fn automatic(&self) -> bool {
            false
        }

        pub fn set_automatic(&self, _: bool) {}
    }
}
