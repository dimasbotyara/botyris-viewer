//! Двуязычная локализация интерфейса (русский и английский).
//!
//! Все строки заданы в одном месте, чтобы легко добавлять новые языки.
//! Комментарии в коде — на русском.

use crate::config::Language;

/// Словарь строк для выбранного языка.
#[derive(Clone, Copy, Debug)]
pub struct I18n {
    pub lang: Language,
}

impl I18n {
    pub fn new(lang: Language) -> Self {
        Self { lang }
    }

    /// Возвращает строку по ключу для текущего языка.
    ///
    /// Ключ — это стабильный идентификатор (`"open"`, `"save_png"` и т. д.),
    /// а не сам текст: так перевод не ломается при правке формулировок.
    pub fn t(&self, key: &str) -> &'static str {
        match (self.lang, key) {
            // --- общие ---
            (Language::Ru, "app_title") | (Language::En, "app_title") => "Botyris Viewer",
            (Language::Ru, "open") => "Открыть",
            (Language::En, "open") => "Open",
            (Language::Ru, "save_png") => "Сохранить как PNG",
            (Language::En, "save_png") => "Save as PNG",
            (Language::Ru, "close") => "Закрыть файл",
            (Language::En, "close") => "Close file",
            (Language::Ru, "language") => "Язык",
            (Language::En, "language") => "Language",
            (Language::Ru, "theme") => "Тема",
            (Language::En, "theme") => "Theme",
            (Language::Ru, "dark") => "Тёмная",
            (Language::En, "dark") => "Dark",
            (Language::Ru, "light") => "Светлая",
            (Language::En, "light") => "Light",
            (Language::Ru, "fullscreen") => "Полный экран",
            (Language::En, "fullscreen") => "Fullscreen",
            (Language::Ru, "exit_fullscreen") => "Выйти из полноэкранного режима",
            (Language::En, "exit_fullscreen") => "Exit fullscreen",
            (Language::Ru, "reset_zoom") => "Сбросить масштаб",
            (Language::En, "reset_zoom") => "Reset zoom",
            (Language::Ru, "zoom") => "Масштаб",
            (Language::En, "zoom") => "Zoom",

            // --- первый запуск ---
            (Language::Ru, "welcome") => "Добро пожаловать! Выберите язык интерфейса.",
            (Language::En, "welcome") => "Welcome! Please choose the interface language.",
            (Language::Ru, "choose_language") => "Выбор языка",
            (Language::En, "choose_language") => "Choose language",

            // --- метаданные ---
            (Language::Ru, "metadata") => "Метаданные",
            (Language::En, "metadata") => "Metadata",
            (Language::Ru, "file_name") => "Имя файла",
            (Language::En, "file_name") => "File name",
            (Language::Ru, "file_size") => "Размер на диске",
            (Language::En, "file_size") => "Size on disk",
            (Language::Ru, "format_version") => "Версия формата",
            (Language::En, "format_version") => "Format version",
            (Language::Ru, "resolution") => "Разрешение",
            (Language::En, "resolution") => "Resolution",
            (Language::Ru, "depth") => "Глубина каналов",
            (Language::En, "depth") => "Channel depth",
            (Language::Ru, "depth_unit") => "бит",
            (Language::En, "depth_unit") => "bits",
            (Language::Ru, "encryption") => "Шифрование",
            (Language::En, "encryption") => "Encryption",
            (Language::Ru, "encrypted_value") => "ChaCha20-Poly1305",
            (Language::En, "encrypted_value") => "ChaCha20-Poly1305",
            (Language::Ru, "plaintext_value") => "открытый текст",
            (Language::En, "plaintext_value") => "plaintext",
            (Language::Ru, "password") => "Пароль",
            (Language::En, "password") => "Password",
            (Language::Ru, "password_hint") => "Введите пароль…",
            (Language::En, "password_hint") => "Enter password…",
            (Language::Ru, "decrypt") => "Расшифровать",
            (Language::En, "decrypt") => "Decrypt",
            (Language::Ru, "no_file") => "Файл не открыт",
            (Language::En, "no_file") => "No file open",

            // --- каналы ---
            (Language::Ru, "channels") => "Каналы",
            (Language::En, "channels") => "Channels",
            (Language::Ru, "channels_hint") => "Выключенный канал при рендере считается нулём",
            (Language::En, "channels_hint") => "A disabled channel is treated as zero",
            (Language::Ru, "all") => "Все",
            (Language::En, "all") => "All",
            (Language::Ru, "none") => "Ни один",
            (Language::En, "none") => "None",

            // --- статус-бар ---
            (Language::Ru, "path") => "Путь",
            (Language::En, "path") => "Path",
            (Language::Ru, "bytes") => "байт",
            (Language::En, "bytes") => "bytes",
            (Language::Ru, "encrypted_status") => "Зашифрован",
            (Language::En, "encrypted_status") => "Encrypted",
            (Language::Ru, "opened_status") => "Открыт",
            (Language::En, "opened_status") => "Opened",
            (Language::Ru, "error") => "Ошибка",
            (Language::En, "error") => "Error",
            (Language::Ru, "texture") => "Текстура",
            (Language::En, "texture") => "Texture",

            // --- большие изображения ---
            (Language::Ru, "large_image_warn") => {
                "Изображение больше 4096 px — для превью оно уменьшено"
            }
            (Language::En, "large_image_warn") => {
                "Image is larger than 4096 px — the preview is downscaled"
            }
            (Language::Ru, "full_render") => "Полный рендер",
            (Language::En, "full_render") => "Full render",
            (Language::Ru, "preview_render") => "Превью",
            (Language::En, "preview_render") => "Preview",

            // --- остальное ---
            (Language::Ru, "drop_hint") => "Перетащите .byr файл в окно или нажмите «Открыть»",
            (Language::En, "drop_hint") => "Drag and drop a .byr file here, or click “Open”",
            (Language::Ru, "export_ok") => "PNG успешно сохранён",
            (Language::En, "export_ok") => "PNG saved successfully",
            (Language::Ru, "export_fail") => "Не удалось сохранить PNG",
            (Language::En, "export_fail") => "Failed to save PNG",
            (Language::Ru, "filter_byr") => "Botyris (.byr)",
            (Language::En, "filter_byr") => "Botyris (.byr)",
            (Language::Ru, "filter_png") => "PNG (.png)",
            (Language::En, "filter_png") => "PNG (.png)",

            // --- ошибки ---
            (Language::Ru, "err_password") => "Неверный пароль или файл повреждён",
            (Language::En, "err_password") => "Wrong password or corrupted file",
            (Language::Ru, "err_password_required") => "Для этого файла нужен пароль",
            (Language::En, "err_password_required") => "A password is required for this file",
            (Language::Ru, "err_legacy") => {
                "Файл версии 1 не поддерживается, пересоздайте его в версии 2"
            }
            (Language::En, "err_legacy") => {
                "Version 1 files are not supported; please re-encode as version 2"
            }
            (Language::Ru, "err_unsupported") => "Неподдерживаемый или повреждённый заголовок",
            (Language::En, "err_unsupported") => "Unsupported or corrupted header",
            (Language::Ru, "err_payload") => "Повреждены пиксельные данные",
            (Language::En, "err_payload") => "Pixel data is corrupted",
            (Language::Ru, "err_io") => "Ошибка ввода-вывода",
            (Language::En, "err_io") => "I/O error",

            _ => "(нет перевода)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_and_english_differ_for_main_actions() {
        let ru = I18n::new(Language::Ru);
        let en = I18n::new(Language::En);
        assert_eq!(ru.t("open"), "Открыть");
        assert_eq!(en.t("open"), "Open");
    }

    #[test]
    fn unknown_key_has_placeholder() {
        assert_eq!(I18n::new(Language::Ru).t("no_such_key"), "(нет перевода)");
    }

    #[test]
    fn app_title_is_the_same_in_both_languages() {
        assert_eq!(
            I18n::new(Language::Ru).t("app_title"),
            I18n::new(Language::En).t("app_title")
        );
    }
}
