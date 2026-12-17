//! Дымовые тесты просмотрщика: проверяем, что модули компилируются и базовая
//! логика (маска каналов, конфигурация, локализация) работает без окна.

use byr_viewer::channels::{reconstruct_rgba, CHANNEL_NAMES};
use byr_viewer::config::{Config, Language, Theme};
use byr_viewer::i18n::I18n;

#[test]
fn modules_compile_and_are_linkable() {
    assert_eq!(CHANNEL_NAMES.len(), 8);
    assert_eq!(CHANNEL_NAMES[0], "R");
    assert_eq!(CHANNEL_NAMES[7], "A");
}

#[test]
fn default_config_is_dark_and_all_channels_on() {
    let config = Config::default();
    assert_eq!(config.language, Language::Ru);
    assert_eq!(config.theme, Theme::Dark);
    assert_eq!(config.channel_mask, [true; 8]);
}

#[test]
fn channel_reconstruction_is_bounded() {
    let pixel = [15_u8, 11, 8, 8, 4, 0, 4, 8];
    let rgba = reconstruct_rgba(&pixel, 4, &[true; 8]);
    assert_eq!(rgba.len(), 4);
    assert!(rgba.iter().all(|&value| value <= 255));
}

#[test]
fn localization_covers_both_languages() {
    assert_eq!(I18n::new(Language::Ru).t("open"), "Открыть");
    assert_eq!(I18n::new(Language::En).t("open"), "Open");
    assert_eq!(I18n::new(Language::Ru).t("decrypt"), "Расшифровать");
    assert_eq!(I18n::new(Language::En).t("decrypt"), "Decrypt");
}
