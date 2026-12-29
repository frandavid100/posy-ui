//! Piezas de interfaz comunes a Leaf, Stem y Petal. El diseño de referencia es el de Leaf.
pub mod about;
pub mod bar;
mod customize;
pub mod dialogs;
pub mod history;
pub mod i18n;
pub mod icons;
pub mod losses;
pub mod menu;
pub mod outline;
pub mod palette;
pub mod review;
pub mod shortcuts;
pub mod sidebar;
pub mod start;
mod style;
pub mod zoom;

pub use about::About;
pub use bar::{Group, Placement, Tool, Toolbar};
pub use history::{History, Room};
pub use i18n::Catalog;
pub use losses::LossesButton;
pub use menu::{ElementMenu, Page};
pub use palette::{Color, Palette};
pub use sidebar::{Sidebar, View};
pub use zoom::Zoom;
