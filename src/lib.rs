//! Piezas de interfaz comunes a Leaf, Stem y Petal. El diseño de referencia es el de Leaf.
pub mod bar;
pub mod dialogs;
pub mod history;
mod i18n;
pub mod icons;
pub mod menu;
pub mod palette;
mod style;
pub mod zoom;

pub use bar::{Group, Placement, Tool, Toolbar};
pub use history::{History, Room};
pub use menu::{ElementMenu, Page};
pub use palette::{Color, Palette};
pub use zoom::Zoom;
