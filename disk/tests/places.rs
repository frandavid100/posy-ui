//! Discos y carpetas de verdad. Los prepara `disk/tests/places.sh`, que lanza esto en cada uno.
use std::{
    fs,
    path::{Path, PathBuf},
};

use posy_disk::{is_damaged, write_or};

const OLD: &[u8] = &[b'o'; 40_000];

/// `POSY_PLACE` es la carpeta. Cada subcarpeta es un caso, con un archivo `a` de 40.000 letras «o»:
/// `normal`, `protegida` (no deja crear archivos), `grupo` (de un grupo ajeno) y `nombres` (con otro
/// enlace). Se guarda algo más largo y algo más corto. `POSY_FULL`: el disco está lleno, y no cabe.
/// `POSY_REFUSES`: los casos en los que se admite que no se pueda guardar, separados por comas.
#[test]
#[ignore = "la lanza places.sh"]
fn place() {
    let place = PathBuf::from(std::env::var_os("POSY_PLACE").expect("POSY_PLACE"));
    let full = std::env::var_os("POSY_FULL").is_some();
    let refuses = std::env::var("POSY_REFUSES").unwrap_or_default();
    let (mut wrong, mut tried) = (vec![], 0);
    for case in ["normal", "protegida", "grupo", "nombres"] {
        let folder = place.join(case);
        let path = folder.join("a");
        if !path.exists() {
            continue;
        }
        tried += 1;
        let names = || fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name()).collect::<std::collections::BTreeSet<_>>();
        let before = names();
        let date = |path: &Path| fs::metadata(path).unwrap().modified().unwrap();
        let sizes: &[usize] = if full { &[6_000_000] } else { &[300_000, 70, 40_000] };
        for size in sizes {
            let (old, when, new) = (fs::read(&path).unwrap(), date(&path), vec![b'n'; *size]);
            let mut inside = false;
            let result = write_or(&path, &new, || inside = true);
            let now = fs::read(&path).unwrap();
            let how = if inside { "dentro" } else { "al lado" };
            println!("{case:>10} {size:>8} {how:>8} {}", result.as_ref().map_or_else(|e| format!("no: {e}"), |()| "guardado".into()));
            let good = match &result {
                Ok(()) => !full && now == new,
                Err(e) => now == old && !is_damaged(e) && date(&path) == when && (full || refuses.split(',').any(|r| r == case)),
            };
            if !good || names() != before {
                wrong.push(format!("{case} {size}: {result:?}, quedan {} letras, {:?}", now.len(), names()));
            }
        }
        if full {
            assert_eq!(fs::read(&path).unwrap(), OLD);
        }
    }
    assert!(tried > 0, "no hay ningún caso en {place:?}");
    // Uno nuevo.
    let new = place.join("normal/nuevo");
    let result = write_or(&new, &vec![b'n'; if full { 6_000_000 } else { 9 }], || ());
    println!("{:>10} {result:?}", "nuevo");
    if result.is_ok() == full || new.exists() == full {
        wrong.push(format!("nuevo: {result:?}"));
    }
    let _ = fs::remove_file(new);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
