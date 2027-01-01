use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    ptr::null,
};

use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle, REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW};

/// Cuántos nombres tiene el archivo. Si no se puede saber, uno, que es lo corriente.
pub fn names(path: &Path, _: &Metadata) -> u64 {
    let Ok(file) = File::open(path) else { return 1 };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let known = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0;
    if known { info.nNumberOfLinks.into() } else { 1 }
}

pub fn create(path: &Path, _: bool) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// De los permisos se encarga `swap`.
pub fn make_alike(_: &File, _: &Metadata, _: &Path) -> bool {
    true
}

/// `ReplaceFileW` conserva los permisos y atributos del que había; `rename` pondría los de la carpeta.
pub fn swap(new: &Path, target: &Path, exists: bool) -> io::Result<()> {
    if !exists {
        return fs::rename(new, target);
    }
    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let done = unsafe { ReplaceFileW(wide(target).as_ptr(), wide(new).as_ptr(), null(), REPLACEFILE_IGNORE_MERGE_ERRORS, null(), null()) };
    if done != 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    // Puede fallar después de haber quitado el de antes: entonces el nuevo es el único que hay.
    if !target.exists() { fs::rename(new, target) } else { Err(error) }
}
