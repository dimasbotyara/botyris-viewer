//! Конфигурация просмотрщика: язык, тема, маска каналов и последний каталог.
//!
//! Файл хранится в каталоге конфигурации пользователя:
//! * Linux — `~/.config/byr-viewer/config.json`;
//! * macOS — `~/Library/Application Support/byr-viewer/config.json`;
//! * Windows — `%APPDATA%/byr-viewer/config.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Язык интерфейса.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ru,
    En,
}

impl Language {
    /// Подпись языка в самом интерфейсе (в его же орфографии).
    pub fn label(&self) -> &'static str {
        match self {
            Self::Ru => "Русский",
            Self::En => "English",
        }
    }
}

/// Тема оформления.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
}

/// Сохраняемые настройки приложения.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    /// Язык интерфейса (выбирается при первом запуске).
    pub language: Language,
    /// Тема оформления (по умолчанию тёмная).
    pub theme: Theme,
    /// Включённые каналы ROYGCBV+A.
    pub channel_mask: [bool; 8],
    /// Последний использованный каталог для файловых диалогов.
    pub last_dir: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::Ru,
            theme: Theme::Dark,
            channel_mask: [true; 8],
            last_dir: None,
        }
    }
}

/// Каталог с настройками приложения.
pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("byr-viewer"))
}

/// Путь к файлу конфигурации.
pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("config.json"))
}

impl Config {
    /// Загружает конфигурацию; при отсутствии или повреждении файла возвращает `None`.
    pub fn load() -> Option<Self> {
        let path = config_path()?;
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Сохраняет конфигурацию. Ошибки игнорируются: настройки не критичны.
    pub fn save(&self) {
        let Some(dir) = config_dir() else {
            return;
        };
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("config.json"), json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_is_all_channels_by_default() {
        let config = Config::default();
        assert_eq!(config.channel_mask, [true; 8]);
        assert_eq!(config.theme, Theme::Dark);
    }

    #[test]
    fn config_serializes_to_json_and_back() {
        let mut config = Config::default();
        config.language = Language::En;
        config.channel_mask[0] = false;
        let json = serde_json::to_string(&config).unwrap();
        let restored: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.language, Language::En);
        assert!(!restored.channel_mask[0]);
        assert!(restored.channel_mask[1]);
    }
}
