//! Общие типы ошибок библиотеки.

use thiserror::Error;

/// Ошибки чтения, проверки и преобразования файлов botyris.
#[derive(Debug, Error)]
pub enum Error {
    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),
    #[error("ошибка обработки изображения: {0}")]
    Image(#[from] image::ImageError),
    #[error("неверный заголовок botyris: {0}")]
    InvalidHeader(String),
    #[error("версия 1 использовала устаревший XOR и не поддерживается; пересоздайте файл в версии 2")]
    LegacyFormat,
    #[error("Ошибка аутентификации: неверный пароль или файл повреждён")]
    AuthenticationFailed,
    #[error("не удалось получить криптографически случайный nonce: {0}")]
    Randomness(String),
    #[error("пароль не должен быть пустым")]
    EmptyPassword,
    #[error("неподдерживаемая глубина каналов: {0} (допустимы 4 и 5)")]
    UnsupportedDepth(u8),
    #[error("размеры изображения должны быть ненулевыми")]
    ZeroDimensions,
    #[error("размер данных переполняет адресное пространство")]
    SizeOverflow,
    #[error("неверная длина payload: ожидалось {expected} байт, получено {actual}")]
    InvalidPayloadLength { expected: usize, actual: usize },
    #[error("неверное число каналов: ожидалось {expected}, получено {actual}")]
    InvalidChannelCount { expected: usize, actual: usize },
    #[error("значение канала {value} не помещается в {depth} бит")]
    ChannelOutOfRange { value: u8, depth: u8 },
    #[error("пароль требуется для чтения зашифрованного файла")]
    PasswordRequired,
}

pub type Result<T> = std::result::Result<T, Error>;
