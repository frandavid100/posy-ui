//! El llavero de verdad. Se pide aparte, porque en un equipo cualquiera escribiría en el del usuario:
//! `cargo test -p posy-ai --test keys -- --ignored saving`, en Linux dentro de `ai/tests/keyring.sh`.
use posy_ai::{Key, Service, keys};

#[test]
#[ignore = "escribe en el llavero"]
fn saving() {
    let app = "io.github.frandavid100.posy.pruebas";
    let other = "io.github.frandavid100.posy.otra";
    let (first, second) = (Key::new("primera-1").unwrap(), Key::new("segunda-2").unwrap());
    keys::delete(app, Service::Mistral).unwrap();
    assert_eq!(keys::load(app, Service::Mistral), Ok(None));
    keys::save(app, Service::Mistral, &first, "Prueba de Posy").unwrap();
    assert_eq!(keys::load(app, Service::Mistral), Ok(Some(first)));
    // Cambiarla no deja dos, y ni otro servicio ni otra app la ven.
    keys::save(app, Service::Mistral, &second, "Prueba de Posy").unwrap();
    assert_eq!(keys::load(app, Service::Mistral), Ok(Some(second)));
    assert_eq!(keys::load(app, Service::OpenAi), Ok(None));
    assert_eq!(keys::load(other, Service::Mistral), Ok(None));
    keys::delete(app, Service::Mistral).unwrap();
    assert_eq!(keys::load(app, Service::Mistral), Ok(None));
    keys::delete(app, Service::Mistral).unwrap();
}

#[test]
#[ignore = "sin llavero"]
fn missing() {
    let app = "io.github.frandavid100.posy.pruebas";
    assert_eq!(keys::load(app, Service::Mistral), Err(keys::Error::Missing));
    assert_eq!(keys::save(app, Service::Mistral, &Key::new("a").unwrap(), "a"), Err(keys::Error::Missing));
}
