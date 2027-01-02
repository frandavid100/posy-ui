//! Piezas de interfaz comunes a Leaf, Stem y Petal. El diseño de referencia es el de Leaf.
pub mod about;
pub mod access;
pub mod assistant;
#[cfg(feature = "ai")]
pub mod assistant_settings;
pub mod bar;
pub mod cards;
#[cfg(feature = "ai")]
pub mod conversation;
mod customize;
pub mod dialogs;
mod fixed;
pub mod history;
pub mod i18n;
pub mod icons;
pub mod keys;
pub mod losses;
mod markdown;
pub mod menu;
pub mod motion;
pub mod outline;
pub mod palette;
pub mod review;
mod rows;
pub mod search;
pub mod section;
pub mod shortcuts;
pub mod sidebar;
pub mod start;
mod style;
pub mod symbols;
pub mod tabs;
pub mod thread;
pub mod thumbnails;
pub mod updates;
pub mod watch;
pub mod zoom;

pub use about::About;
pub use assistant::Assistant;
pub use bar::{Group, Placement, Tool, Toolbar};
pub use history::{History, Room};
pub use i18n::Catalog;
pub use losses::LossesButton;
pub use menu::{ElementMenu, LazyMenu, Page};
pub use motion::animates;
pub use palette::{Color, Palette};
/// Guardar archivos sin poder perder el que había.
pub use posy_disk as disk;
pub use search::Search;
pub use section::SectionName;
pub use sidebar::{Sidebar, View};
pub use watch::{FileWatch, Stamp};
pub use zoom::Zoom;
