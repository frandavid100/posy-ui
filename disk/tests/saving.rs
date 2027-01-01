//! Lo que se puede probar en cualquier máquina. Los discos llenos y las carpetas de red, en `places.rs`.
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use posy_disk::{is_damaged, write, write_or};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("posy-disk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn count(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

/// Guarda y dice si ha tenido que escribir dentro del propio archivo.
fn in_place(path: &Path, text: &str) -> bool {
    let mut asked = false;
    write_or(path, text.as_bytes(), || asked = true).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), text);
    asked
}

#[test]
fn saving_replaces_the_file_and_leaves_nothing_else() {
    let folder = folder("sustituir");
    let path = folder.join(format!("{} – cuentas.xlsx", "Año".repeat(50)));
    for text in ["uno", "dos, más largo", "", "fin"] {
        assert!(!in_place(&path, text));
    }
    assert_eq!(count(&folder), 1);
    assert_eq!(write(&folder, b"uno").unwrap_err().kind(), ErrorKind::IsADirectory);
    assert_eq!(write(&folder.join("no está").join("a"), b"uno").unwrap_err().kind(), ErrorKind::NotFound);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_with_two_names_keeps_both() {
    let folder = folder("nombres");
    let (path, other) = (folder.join("a"), folder.join("b"));
    write(&path, b"uno").unwrap();
    fs::hard_link(&path, &other).unwrap();
    for text in ["bastante más largo", "corto", ""] {
        assert!(in_place(&path, text));
        assert_eq!(fs::read_to_string(&other).unwrap(), text);
    }
    fs::remove_file(other).unwrap();
    assert!(!in_place(&path, "otro"));
    assert_eq!(count(&folder), 1);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn saving_from_several_threads_at_once_leaves_one_whole() {
    let folder = folder("hilos");
    let path = folder.join("a");
    write(&path, b"uno").unwrap();
    std::thread::scope(|scope| {
        for letter in b'a'..b'e' {
            let path = &path;
            // Windows no deja cambiarlo justo mientras lo cambia otro: avisa, y vale.
            scope.spawn(move || (0..20).for_each(|_| assert!(write(path, &[letter; 50_000]).is_ok() || cfg!(windows))));
        }
    });
    let now = fs::read(&path).unwrap();
    assert!(now.len() == 50_000 && now.iter().all(|b| *b == now[0]));
    assert_eq!(count(&folder), 1);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_read_only_file_is_not_changed() {
    let folder = folder("lectura");
    let path = folder.join("a");
    fs::write(&path, "uno").unwrap();
    let writable = fs::metadata(&path).unwrap().permissions();
    let mut locked = writable.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked).unwrap();
    // El superusuario puede escribir en todo: ahí no hay nada que comprobar.
    if fs::OpenOptions::new().append(true).open(&path).is_err() {
        let mut asked = false;
        assert_eq!(write_or(&path, b"dos", || asked = true).unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert!(!asked && fs::read(&path).unwrap() == b"uno");
    }
    fs::set_permissions(&path, writable).unwrap();
    assert_eq!(count(&folder), 1);
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(unix)]
#[test]
fn links_and_permissions_survive() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let folder = folder("enlaces");
    let (real, link) = (folder.join("real"), folder.join("enlace"));
    fs::write(&real, "uno").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
    symlink("real", &link).unwrap();
    assert!(!in_place(&link, "dos"));
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!((fs::read_to_string(&real).unwrap().as_str(), fs::metadata(&real).unwrap().permissions().mode() & 0o777), ("dos", 0o640));
    // Un enlace a un archivo que aún no existe lo crea.
    symlink("nuevo", folder.join("suelto")).unwrap();
    assert!(!in_place(&folder.join("suelto"), "tres"));
    assert_eq!(fs::read_to_string(folder.join("nuevo")).unwrap(), "tres");
    assert_eq!(count(&folder), 4);
    fs::remove_dir_all(folder).unwrap();
}

/// Como con el disco lleno: el sistema no deja a esta prueba, lanzada aparte, escribir más que unos KB.
#[cfg(unix)]
#[test]
fn what_does_not_fit_leaves_the_file_as_it_was() {
    const INSIDE: &str = "POSY_DISK_FULL";
    if let Some(path) = std::env::var_os(INSIDE) {
        let error = write(Path::new(&path), &[b'n'; 9000]).unwrap_err();
        assert!(!is_damaged(&error), "{error:?}");
        return;
    }
    let folder = folder("lleno");
    let (single, double, new) = (folder.join("a"), folder.join("b"), folder.join("c"));
    for path in [&single, &double] {
        fs::write(path, "original").unwrap();
    }
    fs::hard_link(&double, folder.join("b2")).unwrap();
    for path in [&single, &double, &new] {
        let date = || fs::metadata(path).and_then(|m| m.modified()).ok();
        let before = date();
        let test = std::process::Command::new("sh")
            .args(["-c", "trap '' XFSZ; ulimit -f 4; exec \"$@\"", "sh"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "what_does_not_fit_leaves_the_file_as_it_was"])
            .env(INSIDE, path)
            .output()
            .unwrap();
        assert!(test.status.success(), "{test:?}");
        assert_eq!(date(), before, "parece cambiado por otro programa");
    }
    assert!(!new.exists() && fs::read(&single).unwrap() == b"original" && fs::read(&double).unwrap() == b"original");
    assert_eq!(count(&folder), 3);
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(windows)]
#[test]
fn windows_attributes_survive_and_an_open_file_is_not_damaged() {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const HIDDEN: u32 = 2;
    let folder = folder("windows");
    let path = folder.join("a");
    fs::write(&path, "uno").unwrap();
    assert!(std::process::Command::new("attrib").arg("+h").arg(&path).status().unwrap().success());
    write(&path, b"dos").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"dos");
    assert_ne!(fs::metadata(&path).unwrap().file_attributes() & HIDDEN, 0, "sigue oculto");
    // Office no deja escribir en el archivo que tiene abierto.
    let office = fs::OpenOptions::new().read(true).write(true).share_mode(1).open(&path).unwrap();
    assert!(!is_damaged(&write(&path, b"tres").unwrap_err()));
    drop(office);
    assert_eq!(fs::read(&path).unwrap(), b"dos");
    // Otros dejan escribir en él, pero no cambiarlo por otro.
    let other = fs::OpenOptions::new().read(true).share_mode(3).open(&path).unwrap();
    assert!(in_place(&path, "cuatro"));
    drop(other);
    assert_eq!(count(&folder), 1);
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn finder_tags_survive() {
    let folder = folder("etiquetas");
    let path = folder.join("a");
    fs::write(&path, "uno").unwrap();
    let tag = |args: &[&str]| std::process::Command::new("xattr").args(args).arg(&path).output().unwrap();
    assert!(tag(&["-w", "com.apple.metadata:_kMDItemUserTags", "Rojo"]).status.success());
    assert!(!in_place(&path, "dos"));
    assert_eq!(tag(&["-p", "com.apple.metadata:_kMDItemUserTags"]).stdout, b"Rojo\n");
    fs::remove_dir_all(folder).unwrap();
}
