//! Los atajos, con la tecla de cada sistema: Ctrl en Linux y en Windows, Cmd en Mac.
//!
//! Las apps los escriben siempre como en Linux, `"<Control>s"`. Aquí se pasan a los de Mac, también
//! los pocos que cambian de tecla porque el sistema ya usa la suya. Fuera de Mac no cambia nada.
use adw::prelude::*;
use gtk::gdk::{Key, ModifierType};

const MAC: bool = cfg!(target_os = "macos");

/// La tecla de los atajos, para un clic o la rueda: `state.contains(keys::COMMAND)`.
pub const COMMAND: ModifierType = if MAC { ModifierType::META_MASK } else { ModifierType::CONTROL_MASK };

const CONTROL: ModifierType = ModifierType::CONTROL_MASK;
const META: ModifierType = ModifierType::META_MASK;
const ALT: ModifierType = ModifierType::ALT_MASK;
/// En Mac no hay ninguna tecla con este nombre: guarda lo que no es un atajo de la app.
const SUPER: ModifierType = ModifierType::SUPER_MASK;

/// Los que en Mac son otros. Cmd+H oculta la app y F11 enseña el escritorio.
const OTHERS: [(&str, &str); 2] = [("<Control>h", "<Shift><Meta>h"), ("F11", "<Control><Meta>f")];

/// Unas teclas como `"<Control>s"`, o varias separadas por espacios, para este sistema.
pub fn accel(keys: &str) -> String {
    translate(keys, MAC)
}

/// Como `set_accels_for_action`, con las teclas de este sistema.
pub fn set_accels(app: &impl IsA<gtk::Application>, action: &str, keys: &[&str]) {
    let keys: Vec<_> = keys.iter().map(|keys| accel(keys)).collect();
    app.set_accels_for_action(action, &keys.iter().map(String::as_str).collect::<Vec<_>>());
}

/// Cómo se llaman unas teclas en este sistema, para un texto de ayuda: «Ctrl+Z» o «⌘Z».
pub fn label(keys: &str) -> String {
    gtk::accelerator_parse(accel(keys)).map_or_else(String::new, |(key, state)| gtk::accelerator_get_label(key, state).into())
}

/// Los modificadores de una pulsación, como si fuera Linux: en Mac, Cmd llega como Ctrl. Así, lo que
/// decide qué hacer con una tecla no necesita saber en qué sistema está.
///
/// La tecla Control de Mac solo cuenta donde allí también se usa. En las demás llega como
/// `SUPER_MASK`, y también Cmd con las que son del sistema.
pub fn state(key: Key, state: ModifierType) -> ModifierType {
    portable(key, state, MAC)
}

/// Lo mismo al editar un texto que dibuja la app, donde en Mac también cambian las flechas y borrar.
/// Los campos de GTK ya lo hacen solos.
///
/// Opción va por palabras o por párrafos; Cmd, al principio o al final de la línea o del documento.
pub fn text(key: Key, state: ModifierType) -> (Key, ModifierType) {
    editing(key, state, MAC)
}

/// Si una letra con estos modificadores se escribe. En Mac, Opción sirve para escribir: así salen
/// la arroba y los corchetes. Los modificadores son los del evento, sin pasar por `state`.
pub fn writes(state: ModifierType) -> bool {
    types(state, MAC)
}

/// En Mac, Cmd con un número cambia de pestaña antes de que la app lo vea. Se lo quita, para las que
/// lo usan en otra cosa.
pub fn free_digits(tabs: &adw::TabView) {
    if MAC {
        tabs.remove_shortcuts(adw::TabViewShortcuts::ALT_DIGITS | adw::TabViewShortcuts::ALT_ZERO);
    }
}

/// `linux` tal cual o, en Mac, el nombre y sus teclas.
pub(crate) fn tip(linux: &str, name: &str, keys: &str) -> String {
    if MAC { format!("{name} ({})", label(keys)) } else { linux.into() }
}

fn translate(keys: &str, mac: bool) -> String {
    if !mac {
        return keys.into();
    }
    let one = |keys: &str| {
        if let Some((_, other)) = OTHERS.iter().find(|(linux, _)| *linux == keys) {
            return other.to_string();
        }
        let name = keys.rsplit('>').next().unwrap_or(keys);
        let key = Key::from_name(name);
        let alt = keys.contains("<Alt>");
        if key.is_some_and(|key| stays(key, alt)) { keys.into() } else { keys.replace("<Control>", "<Meta>") }
    };
    keys.split(' ').map(one).collect::<Vec<_>>().join(" ")
}

/// Las que en Mac van con Control: las pestañas, y las que con Cmd son del sistema (el buscador y
/// minimizar).
fn stays(key: Key, alt: bool) -> bool {
    match key {
        Key::Tab | Key::KP_Tab | Key::ISO_Left_Tab | Key::space => true,
        Key::Page_Up | Key::KP_Page_Up | Key::Page_Down | Key::KP_Page_Down => true,
        Key::m | Key::M => !alt,
        _ => false,
    }
}

fn portable(key: Key, state: ModifierType, mac: bool) -> ModifierType {
    if !mac {
        return state;
    }
    let (command, control) = (state.contains(META), state.contains(CONTROL));
    let stays = stays(key, state.contains(ALT));
    // Cmd+H y Cmd+Q ya no llegan: son acciones de la aplicación.
    let ours = if stays { control } else { command };
    let rest = if stays { command } else { control };
    let mut state = state - META - CONTROL;
    state.set(CONTROL, ours);
    if rest {
        state |= SUPER;
    }
    state
}

fn editing(key: Key, state: ModifierType, mac: bool) -> (Key, ModifierType) {
    if !mac {
        return (key, state);
    }
    let (command, option, control) = (state.contains(META), state.contains(ALT), state.contains(CONTROL));
    let bare = state - META - ALT;
    let moves = matches!(key, Key::Left | Key::KP_Left | Key::Right | Key::KP_Right | Key::Up | Key::KP_Up | Key::Down | Key::KP_Down);
    let erases = matches!(key, Key::BackSpace | Key::Delete | Key::KP_Delete);
    match key {
        _ if control => {}
        _ if option && !command && (moves || erases) => return (key, bare | CONTROL),
        Key::Left | Key::KP_Left if command && !option => return (Key::Home, bare),
        Key::Right | Key::KP_Right if command && !option => return (Key::End, bare),
        Key::Up | Key::KP_Up if command && !option => return (Key::Home, bare | CONTROL),
        Key::Down | Key::KP_Down if command && !option => return (Key::End, bare | CONTROL),
        _ => {}
    }
    (key, portable(key, state, mac))
}

fn types(state: ModifierType, mac: bool) -> bool {
    !state.intersects(if mac { META | CONTROL } else { CONTROL | ALT | SUPER })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: ModifierType = ModifierType::SHIFT_MASK;
    const NONE: ModifierType = ModifierType::empty();

    #[test]
    fn accelerators() {
        for (linux, mac) in [
            ("<Control>s", "<Meta>s"),
            ("<Control><Shift>z", "<Meta><Shift>z"),
            ("<Control>n <Control>t", "<Meta>n <Meta>t"),
            ("<Control>h", "<Shift><Meta>h"),
            ("<Control>m", "<Control>m"),
            ("<Control><Shift>m", "<Control><Shift>m"),
            ("<Control><Alt>m", "<Meta><Alt>m"),
            ("<Control>space", "<Control>space"),
            ("<Control>Page_Up <Control>Page_Down", "<Control>Page_Up <Control>Page_Down"),
            ("<Control>Left <Shift>Left", "<Meta>Left <Shift>Left"),
            ("<Alt>Return", "<Alt>Return"),
            ("F11", "<Control><Meta>f"),
            ("F5", "F5"),
        ] {
            assert_eq!(translate(linux, true), mac);
            assert_eq!(translate(linux, false), linux);
        }
    }

    #[test]
    fn modifiers() {
        for (key, pressed, seen) in [
            (Key::c, META, CONTROL),
            (Key::v, META | SHIFT, CONTROL | SHIFT),
            (Key::c, CONTROL, SUPER),
            (Key::Left, META, CONTROL),
            (Key::space, CONTROL, CONTROL),
            (Key::Page_Up, CONTROL, CONTROL),
            (Key::m, META, SUPER),
            (Key::m, META | ALT, CONTROL | ALT),
            (Key::a, SHIFT, SHIFT),
            (Key::Return, ALT, ALT),
        ] {
            assert_eq!(portable(key, pressed, true), seen, "{key:?}");
            assert_eq!(portable(key, pressed, false), pressed);
        }
        for (pressed, mac, linux) in [(NONE, true, true), (SHIFT, true, true), (ALT, true, false), (META, false, true), (CONTROL, false, false), (SUPER, true, false)] {
            assert_eq!((types(pressed, true), types(pressed, false)), (mac, linux), "{pressed:?}");
        }
    }

    #[test]
    fn text_keys() {
        for (key, pressed, seen) in [
            (Key::Left, ALT, (Key::Left, CONTROL)),
            (Key::Right, ALT | SHIFT, (Key::Right, CONTROL | SHIFT)),
            (Key::BackSpace, ALT, (Key::BackSpace, CONTROL)),
            (Key::Up, ALT, (Key::Up, CONTROL)),
            (Key::Left, META, (Key::Home, NONE)),
            (Key::Right, META | SHIFT, (Key::End, SHIFT)),
            (Key::Up, META, (Key::Home, CONTROL)),
            (Key::Down, META | SHIFT, (Key::End, CONTROL | SHIFT)),
            (Key::b, META, (Key::b, CONTROL)),
            (Key::Left, NONE, (Key::Left, NONE)),
        ] {
            assert_eq!(editing(key, pressed, true), seen, "{key:?}");
            assert_eq!(editing(key, pressed, false), (key, pressed));
        }
    }
}
