//! Las claves, en el llavero del sistema: el de GNOME o KDE en Linux, el de Mac y el de Windows. Nunca en
//! los ajustes ni en los documentos.
//!
//! Cada app guarda las suyas. Dentro de Flatpak no podría ser de otra manera: allí libsecret usa un
//! archivo cifrado de la propia app, y no hace falta pedir ningún permiso.
//!
//! Todas bloquean, y el sistema puede preguntar la contraseña del llavero: hay que llamarlas en otro hilo.
use std::fmt;

use crate::{Key, Service};

/// Por qué no se puede usar el llavero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No hay ninguno, o falta libsecret. La clave se puede usar hasta cerrar la app.
    Missing,
    /// El usuario no lo ha abierto.
    Locked,
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// `app` es su identificador, como `io.github.frandavid100.stem`, y `label`, lo que se lee en el llavero.
pub fn save(app: &str, service: Service, key: &Key, label: &str) -> Result<(), Error> {
    system::save(app, service.id(), key.reveal(), label)
}

pub fn load(app: &str, service: Service) -> Result<Option<Key>, Error> {
    Ok(system::load(app, service.id())?.as_deref().and_then(Key::new))
}

/// Borrar la que no existe no es un error.
pub fn delete(app: &str, service: Service) -> Result<(), Error> {
    system::delete(app, service.id())
}

#[cfg(all(unix, not(target_os = "macos")))]
mod system {
    //! libsecret, sin enlazarla: se abre al usarla por primera vez y se queda abierta.
    use std::{
        ffi::{CStr, CString, c_char, c_int, c_uint, c_void},
        ptr::null_mut,
        sync::OnceLock,
    };

    use libloading::Library;

    use super::Error;

    #[repr(C)]
    struct Attribute {
        name: *const c_char,
        kind: c_int,
    }

    /// `SecretSchema`, con sus huecos reservados.
    #[repr(C)]
    struct Schema {
        name: *const c_char,
        flags: c_int,
        attributes: [Attribute; 32],
        reserved: c_int,
        reserved_pointers: [*mut c_void; 7],
    }

    #[repr(C)]
    struct GError {
        domain: c_uint,
        code: c_int,
        message: *const c_char,
    }

    type Store = unsafe extern "C" fn(*const Schema, *const c_char, *const c_char, *const c_char, *mut c_void, *mut *mut GError, ...) -> c_int;
    type Lookup = unsafe extern "C" fn(*const Schema, *mut c_void, *mut *mut GError, ...) -> *mut c_char;
    type Clear = unsafe extern "C" fn(*const Schema, *mut c_void, *mut *mut GError, ...) -> c_int;

    struct Secret {
        store: Store,
        lookup: Lookup,
        clear: Clear,
        free: unsafe extern "C" fn(*mut c_char),
        free_error: unsafe extern "C" fn(*mut GError),
        quark: unsafe extern "C" fn(*const c_char) -> c_uint,
    }

    fn secret() -> Result<&'static Secret, Error> {
        static SECRET: OnceLock<Option<Secret>> = OnceLock::new();
        // SAFETY: las firmas son las de la API estable de libsecret 0.18 o posterior y de GLib, que
        // libsecret trae consigo. La biblioteca no se cierra nunca.
        let open = || unsafe {
            let library = Library::new("libsecret-1.so.0").ok()?;
            let secret = Secret {
                store: *library.get(b"secret_password_store_sync\0").ok()?,
                lookup: *library.get(b"secret_password_lookup_sync\0").ok()?,
                clear: *library.get(b"secret_password_clear_sync\0").ok()?,
                free: *library.get(b"secret_password_free\0").ok()?,
                free_error: *library.get(b"g_error_free\0").ok()?,
                quark: *library.get(b"g_quark_from_string\0").ok()?,
            };
            std::mem::forget(library);
            Some(secret)
        };
        SECRET.get_or_init(open).as_ref().ok_or(Error::Missing)
    }

    fn schema() -> Schema {
        let mut attributes = [const { Attribute { name: std::ptr::null(), kind: 0 } }; 32];
        attributes[0].name = c"app".as_ptr();
        attributes[1].name = c"service".as_ptr();
        Schema { name: c"io.github.frandavid100.posy.Assistant".as_ptr(), flags: 0, attributes, reserved: 0, reserved_pointers: [null_mut(); 7] }
    }

    fn text(value: &str) -> Result<CString, Error> {
        CString::new(value).map_err(|_| Error::Other("nul".into()))
    }

    /// El error de GLib, que queda liberado.
    fn done(secret: &Secret, error: *mut GError) -> Result<(), Error> {
        if error.is_null() {
            return Ok(());
        }
        // SAFETY: `error` viene de libsecret, no es nulo y no se usa después.
        unsafe {
            let (domain, code) = ((*error).domain, (*error).code);
            let message = CStr::from_ptr((*error).message).to_string_lossy().into_owned();
            (secret.free_error)(error);
            let is = |name: &CStr| (secret.quark)(name.as_ptr()) == domain;
            // SECRET_ERROR_IS_LOCKED y G_IO_ERROR_CANCELLED: se ha cerrado la pregunta.
            Err(if (is(c"secret-error") && code == 2) || (is(c"g-io-error-quark") && code == 19) {
                Error::Locked
            } else if is(c"g-dbus-error-quark") || is(c"g-io-error-quark") {
                // No hay sesión de D-Bus, o nadie que atienda.
                Error::Missing
            } else {
                Error::Other(message)
            })
        }
    }

    pub fn save(app: &str, service: &str, key: &str, label: &str) -> Result<(), Error> {
        let secret = secret()?;
        let (app, service, key, label) = (text(app)?, text(service)?, text(key)?, text(label)?);
        let mut error = null_mut();
        // SAFETY: los textos y el esquema viven hasta que vuelve, y la lista de atributos acaba en nulo.
        let stored = unsafe {
            (secret.store)(
                &schema(),
                c"default".as_ptr(),
                label.as_ptr(),
                key.as_ptr(),
                null_mut(),
                &mut error,
                c"app".as_ptr(),
                app.as_ptr(),
                c"service".as_ptr(),
                service.as_ptr(),
                null_mut::<c_char>(),
            )
        };
        done(secret, error)?;
        // Sin error y sin guardar: se ha cerrado la pregunta.
        if stored == 0 { Err(Error::Locked) } else { Ok(()) }
    }

    pub fn load(app: &str, service: &str) -> Result<Option<String>, Error> {
        let secret = secret()?;
        let (app, service) = (text(app)?, text(service)?);
        let mut error = null_mut();
        // SAFETY: como en `save`. Lo que devuelve se copia y se libera con su propia función.
        unsafe {
            let found = (secret.lookup)(&schema(), null_mut(), &mut error, c"app".as_ptr(), app.as_ptr(), c"service".as_ptr(), service.as_ptr(), null_mut::<c_char>());
            done(secret, error)?;
            if found.is_null() {
                return Ok(None);
            }
            let key = CStr::from_ptr(found).to_str().ok().map(Into::into);
            (secret.free)(found);
            Ok(key)
        }
    }

    pub fn delete(app: &str, service: &str) -> Result<(), Error> {
        let secret = secret()?;
        let (app, service) = (text(app)?, text(service)?);
        let mut error = null_mut();
        // SAFETY: como en `save`.
        unsafe {
            (secret.clear)(&schema(), null_mut(), &mut error, c"app".as_ptr(), app.as_ptr(), c"service".as_ptr(), service.as_ptr(), null_mut::<c_char>());
        }
        done(secret, error)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

    use super::Error;

    const NOT_FOUND: i32 = -25300;

    fn error(error: security_framework::base::Error) -> Error {
        match error.code() {
            // No se puede preguntar, el usuario ha cerrado la pregunta, o la contraseña no es esa.
            -25308 | -128 | -25293 => Error::Locked,
            -25291 | -25307 => Error::Missing,
            _ => Error::Other(error.to_string()),
        }
    }

    /// Mac enseña el nombre del servicio: no hay otro sitio para `label`.
    pub fn save(app: &str, service: &str, key: &str, _label: &str) -> Result<(), Error> {
        set_generic_password(app, service, key.as_bytes()).map_err(error)
    }

    pub fn load(app: &str, service: &str) -> Result<Option<String>, Error> {
        match get_generic_password(app, service) {
            Ok(key) => Ok(String::from_utf8(key).ok()),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(error(e)),
        }
    }

    pub fn delete(app: &str, service: &str) -> Result<(), Error> {
        match delete_generic_password(app, service) {
            Err(e) if e.code() != NOT_FOUND => Err(error(e)),
            _ => Ok(()),
        }
    }
}

#[cfg(windows)]
mod system {
    use std::ptr::null_mut;

    use windows_sys::Win32::{
        Foundation::{ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND},
        Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW},
    };

    use super::Error;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn name(app: &str, service: &str) -> Vec<u16> {
        wide(&format!("{app}/{service}"))
    }

    fn last() -> Option<Error> {
        let error = std::io::Error::last_os_error();
        match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_NOT_FOUND) => None,
            Some(ERROR_NO_SUCH_LOGON_SESSION) => Some(Error::Missing),
            _ => Some(Error::Other(error.to_string())),
        }
    }

    pub fn save(app: &str, service: &str, key: &str, label: &str) -> Result<(), Error> {
        let (mut name, mut label) = (name(app, service), wide(label));
        // SAFETY: todos los campos admiten ceros.
        let mut credential: CREDENTIALW = unsafe { std::mem::zeroed() };
        credential.Type = CRED_TYPE_GENERIC;
        credential.TargetName = name.as_mut_ptr();
        credential.Comment = label.as_mut_ptr();
        credential.CredentialBlobSize = key.len() as u32;
        credential.CredentialBlob = key.as_ptr().cast_mut();
        credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
        // SAFETY: lo que señala `credential` vive hasta que vuelve, y Windows solo lo lee.
        if unsafe { CredWriteW(&credential, 0) } == 0 { Err(last().unwrap_or(Error::Missing)) } else { Ok(()) }
    }

    pub fn load(app: &str, service: &str) -> Result<Option<String>, Error> {
        let mut found: *mut CREDENTIALW = null_mut();
        // SAFETY: si devuelve algo, `found` señala una credencial válida hasta `CredFree`.
        unsafe {
            if CredReadW(name(app, service).as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
                return last().map_or(Ok(None), Err);
            }
            let size = (*found).CredentialBlobSize as usize;
            let key = if size == 0 { Vec::new() } else { std::slice::from_raw_parts((*found).CredentialBlob, size).to_vec() };
            CredFree(found.cast());
            Ok(String::from_utf8(key).ok())
        }
    }

    pub fn delete(app: &str, service: &str) -> Result<(), Error> {
        // SAFETY: el nombre acaba en cero y vive hasta que vuelve.
        if unsafe { CredDeleteW(name(app, service).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 { last().map_or(Ok(()), Err) } else { Ok(()) }
    }
}
