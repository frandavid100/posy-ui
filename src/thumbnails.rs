//! Las miniaturas del historial: una imagen pequeña por archivo, que la app guarda al abrirlo o al
//! guardarlo. Así el panel Inicio no tiene que abrir ninguno.
use std::{
    collections::HashSet,
    fs, io,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use gtk::{gdk, gio, glib, graphene, gsk, prelude::*};

/// El doble del ancho con que se ven, para pantallas de alta densidad.
const WIDTH: f32 = 336.0;

/// Lo que acaba de guardarse puede no estar aún en la lista de recientes.
const FRESH: Duration = Duration::from_secs(10);

pub(crate) enum Thumbnail {
    Image(gdk::Texture),
    Locked,
}

/// Guarda la miniatura del archivo `uri`: su primera página, hoja o diapositiva. Con `None`, porque
/// tiene contraseña, borra la que hubiera y en su lugar sale un candado. Después de apuntar el
/// archivo en `gtk::RecentManager`. Dibuja ahora y escribe en otro hilo.
pub fn keep(app: &str, uri: &str, image: Option<&gdk::Paintable>) {
    // Un archivo vacío es un candado.
    let texture = match image.map(draw) {
        Some(None) => return,
        Some(Some(texture)) => Some(texture),
        None => None,
    };
    let file = folder(app).join(name(uri));
    let listed = listed(app);
    let app = app.to_owned();
    gio::spawn_blocking(move || {
        let bytes = texture.map(|texture| texture.save_to_png_bytes());
        if let Err(e) = write(&file, bytes.as_deref().unwrap_or_default()) {
            // Se queda la que hubiera: mejor ninguna que la de un archivo que ahora tiene contraseña.
            let _ = fs::remove_file(&file);
            glib::g_warning!("posy-ui", "No se ha podido guardar una miniatura: {e}");
        }
        prune(&app, &listed);
    });
}

/// Borra las miniaturas de los archivos que ya no están en la lista de recientes. Se llama sola al
/// guardar otra; hay que llamarla después de «Borrar recientes».
pub fn clean(app: &str) {
    prune(app, &listed(app));
}

pub(crate) fn load(app: &str, uris: &[String]) -> Vec<Option<Thumbnail>> {
    let folder = folder(app);
    let one = |uri: &String| {
        let bytes = fs::read(folder.join(name(uri))).ok()?;
        if bytes.is_empty() { Some(Thumbnail::Locked) } else { gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok().map(Thumbnail::Image) }
    };
    uris.iter().map(one).collect()
}

fn folder(app: &str) -> PathBuf {
    glib::user_cache_dir().join(app.to_lowercase()).join("recent")
}

fn name(uri: &str) -> String {
    let sum = glib::compute_checksum_for_string(glib::ChecksumType::Sha256, uri).unwrap_or_default();
    format!("{sum}.png")
}

fn listed(app: &str) -> HashSet<String> {
    gtk::RecentManager::default().items().iter().filter(|item| item.has_application(app)).map(|item| name(&item.uri())).collect()
}

fn prune(app: &str, listed: &HashSet<String>) {
    for file in fs::read_dir(folder(app)).into_iter().flatten().flatten() {
        let fresh = || file.metadata().and_then(|m| m.modified()).is_ok_and(|then| SystemTime::now().duration_since(then).is_ok_and(|age| age < FRESH));
        if !listed.contains(&*file.file_name().to_string_lossy()) && (listed.is_empty() || !fresh()) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Solo la puede leer el usuario: enseña lo que hay en el documento.
fn write(file: &PathBuf, bytes: &[u8]) -> io::Result<()> {
    let folder = file.parent().unwrap();
    let mut new = fs::DirBuilder::new();
    new.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    new.create(folder)?;
    // De una vez: a medias, un archivo vacío parecería un candado.
    let half = file.with_extension("tmp");
    fs::write(&half, bytes)?;
    fs::rename(half, file)
}

/// La reduce, sobre blanco, y sin la tarjeta gráfica.
fn draw(image: &gdk::Paintable) -> Option<gdk::Texture> {
    let ratio = Some(image.intrinsic_aspect_ratio()).filter(|r| *r > 0.0).unwrap_or(1.6) as f32;
    // Una hoja muy larga se corta por abajo.
    let (height, shown) = (WIDTH / ratio, (WIDTH / ratio).min(WIDTH * 1.5));
    let snapshot = gtk::Snapshot::new();
    let area = graphene::Rect::new(0.0, 0.0, WIDTH, shown);
    snapshot.push_clip(&area);
    snapshot.append_color(&gdk::RGBA::WHITE, &area);
    image.snapshot(&snapshot, WIDTH as f64, height as f64);
    snapshot.pop();
    let renderer = gsk::CairoRenderer::new();
    renderer.realize_for_display(&gdk::Display::default()?).ok()?;
    let texture = renderer.render_texture(snapshot.to_node()?, Some(&area));
    renderer.unrealize();
    Some(texture)
}
