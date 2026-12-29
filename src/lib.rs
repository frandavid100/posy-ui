//! Piezas de interfaz comunes a Leaf, Stem y Petal. El diseño de referencia es el de Leaf.
pub mod bar;
mod i18n;
pub mod menu;
mod style;

pub use bar::{Group, Placement, Tool, Toolbar};
pub use menu::{ElementMenu, Page};
