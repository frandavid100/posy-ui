use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt, fchown},
    path::Path,
};

/// Cuántos nombres tiene el archivo.
pub fn names(_: &Path, m: &Metadata) -> u64 {
    m.nlink()
}

/// Mientras se escribe el que va a sustituir a otro, nadie más puede leerlo.
pub fn create(path: &Path, replaces: bool) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).mode(if replaces { 0o600 } else { 0o666 }).open(path)
}

/// Le pone el dueño, el grupo y los permisos del que va a sustituir, y dice si han quedado iguales. Se
/// mira el resultado y no si ha fallado: las carpetas de red y las memorias USB no admiten cambios,
/// pero en ellas todos los archivos tienen lo mismo.
pub fn make_alike(file: &File, old: &Metadata, _target: &Path) -> bool {
    let owner = |m: &Metadata| (m.uid(), m.gid());
    if file.metadata().is_ok_and(|m| owner(&m) != owner(old)) {
        let _ = fchown(file, Some(old.uid()), Some(old.gid()));
    }
    #[cfg(target_os = "macos")]
    keep_extras(file, _target);
    let _ = file.set_permissions(old.permissions());
    file.metadata().is_ok_and(|m| owner(&m) == owner(old) && m.mode() == old.mode())
}

/// Las etiquetas del Finder y los permisos por usuario van aparte del contenido. Si el disco no los
/// admite, se guarda igual.
#[cfg(target_os = "macos")]
fn keep_extras(file: &File, target: &Path) {
    use std::os::fd::AsRawFd;
    if let Ok(old) = File::open(target) {
        unsafe { libc::fcopyfile(old.as_raw_fd(), file.as_raw_fd(), std::ptr::null_mut(), libc::COPYFILE_ACL | libc::COPYFILE_XATTR) };
    }
}

pub fn swap(new: &Path, target: &Path, _: bool) -> io::Result<()> {
    fs::rename(new, target)
}
