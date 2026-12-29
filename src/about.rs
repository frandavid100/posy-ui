//! «Acerca de», con lo mismo en las tres apps.
use adw::prelude::*;
use gtk::glib;

/// Lo que cambia de una app a otra. Los textos, ya traducidos.
pub struct About<'a> {
    pub name: &'a str,
    /// El identificador de la app, que es también el nombre de su icono.
    pub id: &'a str,
    pub version: &'a str,
    pub developer: &'a str,
    /// Qué es la app, en una frase.
    pub comments: &'a str,
    /// La página del repositorio en GitHub. De ella sale también la de avisar de un problema.
    pub repository: Option<&'a str>,
    /// Las novedades de esta versión, una por línea. Sin ellas no se ofrece verlas.
    pub news: &'a [&'a str],
}

impl About<'_> {
    /// El diálogo, sin abrir: la app puede añadirle sus agradecimientos y licencias.
    pub fn dialog(&self) -> adw::AboutDialog {
        let dialog = adw::AboutDialog::builder()
            .application_name(self.name)
            .application_icon(self.id)
            .version(self.version)
            .developer_name(self.developer)
            .license_type(gtk::License::Gpl30)
            .comments(self.comments)
            .debug_info(debug_info(self.name, self.version))
            .debug_info_filename(format!("{}-debug-info.txt", self.name.to_lowercase()))
            .build();
        if let Some(page) = self.repository {
            dialog.set_website(page);
            dialog.set_issue_url(&format!("{page}/issues"));
        }
        if !self.news.is_empty() {
            let news: String = self.news.iter().map(|text| format!("<li>{}</li>", glib::markup_escape_text(text))).collect();
            dialog.set_release_notes_version(self.version);
            dialog.set_release_notes(&format!("<ul>{news}</ul>"));
        }
        dialog
    }

    pub fn show(&self, parent: &impl IsA<gtk::Widget>) {
        self.dialog().present(Some(parent));
    }
}

/// Lo que hace falta saber del ordenador para entender un fallo. No identifica a nadie ni nombra
/// ningún archivo, y va en inglés para quien lo lea.
fn debug_info(name: &str, version: &str) -> String {
    let system = |path: &str, key: &str| {
        let text = std::fs::read_to_string(path).ok()?;
        text.lines().find_map(|line| line.strip_prefix(key)).map(|value| value.trim_matches('"').to_owned())
    };
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| "-".into());
    let package = system("/.flatpak-info", "runtime=")
        .map(|runtime| format!("Flatpak, {}", runtime.trim_start_matches("runtime/")))
        .or_else(|| std::env::var_os("APPIMAGE").map(|_| "AppImage".into()))
        .unwrap_or_else(|| "native".into());
    let lines = [
        (name, version.to_owned()),
        ("Package", package),
        ("System", system("/etc/os-release", "PRETTY_NAME=").unwrap_or_else(|| "-".into())),
        ("GTK", format!("{}.{}.{}", gtk::major_version(), gtk::minor_version(), gtk::micro_version())),
        ("libadwaita", format!("{}.{}.{}", adw::major_version(), adw::minor_version(), adw::micro_version())),
        ("Desktop", variable("XDG_CURRENT_DESKTOP")),
        ("Session", variable("XDG_SESSION_TYPE")),
        ("Language", variable("LANG")),
    ];
    lines.iter().map(|(name, value)| format!("{name}: {value}\n")).collect()
}
