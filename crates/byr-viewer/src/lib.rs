//! Библиотека GUI-просмотрщика botyris.
//!
//! Бинарь `byr-viewer` использует эту же библиотеку: точка входа только
//! создаёт окно и запускает `eframe`.

pub mod app;
pub mod channels;
pub mod config;
pub mod i18n;
pub mod image;

pub use app::ViewerApp;
pub use config::{Config, Language, Theme};
