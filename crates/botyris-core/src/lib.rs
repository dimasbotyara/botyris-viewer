//! Реализация спектрального формата изображений botyris (.byr).

pub mod bitpack;
pub mod converter;
pub mod decoder;
pub mod encoder;
pub mod encryption;
pub mod error;
pub mod header;

pub use error::{Error, Result};
