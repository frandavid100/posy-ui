//! Escribir archivos sin poder perder el que había: ni con el disco lleno, ni en carpetas protegidas,
//! compartidas o de red. GIO no sirve: en varias de ellas vacía el original antes de escribir.
//!
//! Son los módulos de Stem y de Petal, con lo mejor de cada uno. No depende de GTK, para probarlo en
//! Windows y en Mac sin instalarlo. Se puede llamar desde cualquier hilo, y nunca desde el de la
//! interfaz: una carpeta de red puede tardar.
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

#[cfg_attr(unix, path = "unix.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod system;

/// El archivo se ha quedado a medias y no se ha podido volver a poner lo que tenía.
#[derive(Debug)]
struct Damaged(io::Error);

impl std::fmt::Display for Damaged {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Damaged {}

/// Con cualquier otro error, el original sigue como estaba. Con este no: hay que pedir que se guarde
/// en otro sitio y conservar la copia de recuperación.
pub fn is_damaged(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<Damaged>())
}

/// EIO; en Windows, ERROR_IO_DEVICE, porque ahí el 5 es que no hay permiso.
const BROKEN_DISK: i32 = if cfg!(windows) { 1117 } else { 5 };

/// Así contestan también las carpetas de red a las que no les queda sitio.
pub fn is_broken(e: &io::Error) -> bool {
    e.raw_os_error() == Some(BROKEN_DISK)
}

/// Escribe el archivo entero, o lo deja como estaba. Sigue los enlaces y conserva los permisos.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_or(path, bytes, || ())
}

/// Como [`write`]. `before_overwriting` se llama si no hay más remedio que escribir dentro del propio
/// archivo, y antes de tocarlo: es el momento de dejar una copia de recuperación, porque un apagón
/// entonces lo dejaría a medias. Corre en el mismo hilo que esta función.
pub fn write_or(path: &Path, bytes: &[u8], before_overwriting: impl FnOnce()) -> io::Result<()> {
    // Si aún no está, la carpeta de verdad: también ella puede ser un enlace.
    let inside = || Some(fs::canonicalize(path.parent()?).ok()?.join(path.file_name()?));
    let target = fs::canonicalize(path).ok().or_else(inside).unwrap_or_else(|| path.to_path_buf());
    let _turn = Turn::wait(&target);
    // Un enlace que no se ha podido seguir hasta un archivo: se escribe a través de él.
    let link = fs::symlink_metadata(&target).is_ok_and(|m| m.is_symlink());
    let old = match fs::metadata(&target) {
        Ok(m) if m.is_dir() => return Err(ErrorKind::IsADirectory.into()),
        Ok(m) if !m.is_file() => return Err(ErrorKind::InvalidInput.into()),
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            // En el portal de Flatpak solo se puede crear el archivo elegido.
            if !link && !in_portal(&target) {
                match replace(&target, bytes, None) {
                    Err(Failure::Impossible) => {}
                    Err(Failure::Error(e)) => return Err(e),
                    Ok(()) => return Ok(()),
                }
            }
            return create(&target, bytes);
        }
        // Puede estar y no verse: crearlo lo vaciaría.
        Err(e) => return Err(e),
    };
    // Uno de solo lectura no se cambia, aunque la carpeta deje poner otro en su sitio. Se abre para
    // añadir porque las carpetas de red de GNOME no dejan abrirlo para escribir sin vaciarlo.
    OpenOptions::new().append(true).open(&target)?;
    // Sustituir uno con varios nombres separaría los demás.
    if !link && system::names(&target, &old) == 1 && !is_remote_through_portal(&target) {
        match replace(&target, bytes, Some(&old)) {
            Err(Failure::Impossible) => {}
            Err(Failure::Error(e)) => return Err(e),
            Ok(()) => return Ok(()),
        }
    }
    overwrite(&target, bytes, before_overwriting)
}

/// Dos hilos no guardan a la vez en el mismo archivo. En Windows, mientras uno lo cambia, el otro lo ve
/// desaparecer. Lo demás no espera, que una carpeta de red puede tardar.
struct Turn(PathBuf);

static BUSY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static FREE: Condvar = Condvar::new();

impl Turn {
    fn wait(target: &Path) -> Self {
        let busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
        let mut busy = FREE.wait_while(busy, |busy| busy.iter().any(|path| path == target)).unwrap_or_else(PoisonError::into_inner);
        busy.push(target.into());
        Self(target.into())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.lock().unwrap_or_else(PoisonError::into_inner).retain(|path| *path != self.0);
        FREE.notify_all();
    }
}

enum Failure {
    /// Este archivo no se puede sustituir por otro, pero quizá sí escribir dentro de él.
    Impossible,
    /// El original se queda como está: escribir dentro tampoco saldría bien.
    Error(io::Error),
}

/// Un fallo al preparar el cambio. La carpeta puede no admitir archivos nuevos; pero sin sitio o sin
/// conexión tampoco se podría escribir dentro.
fn preparing(e: io::Error) -> Failure {
    use ErrorKind::*;
    let hopeless = matches!(
        e.kind(),
        StorageFull
            | QuotaExceeded
            | FileTooLarge
            | ReadOnlyFilesystem
            | NotConnected
            | ConnectionReset
            | ConnectionAborted
            | BrokenPipe
            | TimedOut
            | HostUnreachable
            | NetworkUnreachable
            | NetworkDown
            | StaleNetworkFileHandle
    );
    if hopeless || is_broken(&e) { Failure::Error(e) } else { Failure::Impossible }
}

/// Escribe uno nuevo al lado y, cuando está completo, lo pone en el sitio del otro.
fn replace(target: &Path, bytes: &[u8], old: Option<&Metadata>) -> Result<(), Failure> {
    let (new, file) = beside(target, old.is_some()).map_err(preparing)?;
    let done = (|| {
        if let Some(old) = old
            && !system::make_alike(&file, old, target)
        {
            return Err(Failure::Impossible);
        }
        // Se cierra antes de mirarlo: en las carpetas de red no llega todo hasta entonces, y Windows
        // no mueve un archivo abierto.
        finish(file, bytes).and_then(|()| check(&new, bytes)).map_err(Failure::Error)?;
        system::swap(&new, target, old.is_some()).map_err(preparing)
    })();
    if done.is_err() {
        // Windows puede haber quitado ya el de antes: entonces el nuevo es lo único que hay.
        if old.is_some() && fs::symlink_metadata(target).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
            return Err(Failure::Error(io::Error::other(Damaged(ErrorKind::NotFound.into()))));
        }
        let _ = fs::remove_file(&new);
    } else if let Some(folder) = target.parent().and_then(|p| File::open(p).ok()) {
        // Para que el cambio de archivo también aguante un corte de luz.
        let _ = folder.sync_all();
    }
    done
}

/// Un archivo vacío en la misma carpeta. Su nombre no se repite aunque se guarde desde varios hilos.
fn beside(target: &Path, replaces: bool) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Corto, para que quepa aunque el nombre sea de los más largos.
    let short: String = target.file_name().unwrap_or_default().to_string_lossy().chars().take(40).collect();
    loop {
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let new = target.with_file_name(format!(".{short}.{}-{next}.tmp", std::process::id()));
        match system::create(&new, replaces) {
            // De una vez que la app se cerró a mitad. Puede ser lo único que quedó de aquello: no se toca.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            file => return Ok((new, file?)),
        }
    }
}

/// Crea el archivo en su sitio. Si no cabe, no queda nada.
fn create(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let file = File::create(target)?;
    finish(file, bytes).and_then(|()| check(target, bytes)).inspect_err(|_| {
        // Ahora un enlace ya lleva hasta él.
        let _ = fs::canonicalize(target).and_then(fs::remove_file);
    })
}

/// Un archivo de una carpeta de red, abierto dentro de Flatpak. Ahí no se pueden crear otros, y cada
/// intento deja uno vacío en la carpeta.
fn is_remote_through_portal(path: &Path) -> bool {
    in_portal(path) && OpenOptions::new().write(true).open(path).is_err_and(|e| e.kind() == ErrorKind::Unsupported)
}

fn in_portal(path: &Path) -> bool {
    let own = std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|run| path.starts_with(Path::new(&run).join("doc")));
    let user = path.strip_prefix("/run/user").is_ok_and(|rest| rest.components().nth(1).is_some_and(|c| c.as_os_str() == "doc"));
    cfg!(target_os = "linux") && (own || user || path.starts_with("/run/flatpak/doc"))
}

/// Escribe dentro del archivo. Primero, y detrás de lo que hay, lo que ocupa de más: si no cabe, se
/// quita. Si falla después, se le devuelve lo que tenía.
fn overwrite(target: &Path, bytes: &[u8], before: impl FnOnce()) -> io::Result<()> {
    let old = fs::read(target)?;
    let date = fs::metadata(target)?.modified();
    before();
    let more = bytes.get(old.len()..).unwrap_or_default();
    let longer = old.len() + more.len();
    let reserved = match more {
        [] => Ok(()),
        _ => OpenOptions::new().append(true).open(target).and_then(|file| finish(file, more)).and_then(|()| match fs::metadata(target)?.len() == longer as u64 {
            true => Ok(()),
            false => Err(incomplete()),
        }),
    };
    reserved.and_then(|()| fill(target, bytes)).map_err(|e| if restore(target, &old, date) { e } else { io::Error::other(Damaged(e)) })
}

/// Devuelve al archivo lo que tenía, y la fecha, para que no parezca que lo ha cambiado otro programa.
fn restore(target: &Path, old: &[u8], date: io::Result<SystemTime>) -> bool {
    let open = || OpenOptions::new().append(true).open(target);
    let same = || fs::read(target).is_ok_and(|now| now == old);
    // Al cortar lo añadido puede bastar, y no se vuelve a escribir nada.
    let _ = open().and_then(|file| file.set_len(old.len() as u64));
    let done = same() || fill(target, old).is_ok() || same();
    if done && let Ok(date) = date {
        let _ = OpenOptions::new().write(true).open(target).or_else(|_| open()).and_then(|file| file.set_modified(date));
    }
    done
}

/// Cambia todo lo que hay en un archivo, sin vaciarlo antes si se puede.
fn fill(target: &Path, bytes: &[u8]) -> io::Result<()> {
    match OpenOptions::new().write(true).open(target) {
        // Las carpetas de red de GNOME solo dejan añadir o empezar de cero. Ahí se vuelve a leer,
        // porque los fallos pueden no verse.
        Err(e) if e.kind() == ErrorKind::Unsupported => {
            finish(File::create(target)?, bytes)?;
            if fs::read(target)? == bytes { Ok(()) } else { Err(incomplete()) }
        }
        file => {
            let mut file = file?;
            file.write_all(bytes)?;
            file.set_len(bytes.len() as u64)?;
            sync(&file)?;
            drop(file);
            check(target, bytes)
        }
    }
}

/// Escribe y cierra.
fn finish(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    sync(&file)
}

/// Hay carpetas que no saben hacerlo; no por eso ha fallado la escritura.
fn sync(file: &File) -> io::Result<()> {
    // En macOS, ENOTTY y ENOTSUP: es lo que contestan muchas carpetas de red.
    let cannot = |e: &io::Error| matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) || cfg!(target_os = "macos") && matches!(e.raw_os_error(), Some(25 | 45));
    file.sync_all().or_else(|e| if cannot(&e) { Ok(()) } else { Err(e) })
}

/// Lo que falla al cerrar un archivo no se sabe si no se mira. Hay carpetas que tardan en decir bien
/// lo que ocupa: entonces se lee.
fn check(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let whole = fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64) || fs::read(path).is_ok_and(|found| found == bytes);
    if whole { Ok(()) } else { Err(incomplete()) }
}

fn incomplete() -> io::Error {
    io::Error::from_raw_os_error(BROKEN_DISK)
}
