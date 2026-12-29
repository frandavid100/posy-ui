//! Reúne los iconos en un solo archivo, que va dentro de la biblioteca.
use std::{env, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=data");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("posy.gresource");
    let done = Command::new("glib-compile-resources")
        .arg("--sourcedir=data")
        .arg(format!("--target={}", out.display()))
        .arg("data/posy.gresource.xml")
        .status()
        .expect("hace falta glib-compile-resources, que viene con las cabeceras de GLib");
    assert!(done.success(), "no se han podido reunir los iconos");
}
