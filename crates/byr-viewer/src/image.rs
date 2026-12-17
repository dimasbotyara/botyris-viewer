//! Декодирование BYR и построение изображения для отображения в egui.
//!
//! Модуль намеренно не использует `decoder::decode_byr`, потому что тому нужен
//! файл на выход: просмотрщику требуются сырые спектральные каналы, чтобы
//! применять маску каналов и масштабировать превью без потери качества.

use crate::channels::{reconstruct_rgba, CHANNEL_COUNT};
use crate::config::{Language, Theme};
use crate::i18n::I18n;
use egui::ColorImage;
use std::borrow::Cow;
use std::path::Path;

/// Если сторона изображения больше — показываем предупреждение и уменьшаем превью.
pub const LARGE_IMAGE_SIDE: usize = 4096;

/// Максимальная сторона текстуры превью для больших изображений.
pub const PREVIEW_MAX_SIDE: usize = 2048;

/// Декодированное изображение: сырые каналы ROYGCBV+A и метаданные.
pub struct DecodedImage {
    pub header: botyris::header::Header,
    /// Каналы подряд: 8 байт на пиксель, порядок пикселей — слева направо сверху вниз.
    pub spectral: Vec<u8>,
    pub width: usize,
    pub height: usize,
    /// Размер файла на диске в байтах.
    pub file_size: u64,
}

/// Декодирует файл .byr. Пароль нужен только для зашифрованных файлов.
pub fn decode_file(path: &Path, password: Option<&str>) -> Result<DecodedImage, botyris::Error> {
    let data = std::fs::read(path)?;
    let mut decoded = decode_bytes(&data, password)?;
    decoded.file_size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    Ok(decoded)
}

/// Декодирует BYR из памяти. Заголовок проверяется до расшифровки.
pub fn decode_bytes(data: &[u8], password: Option<&str>) -> Result<DecodedImage, botyris::Error> {
    let header = botyris::header::Header::read_from(data)?;
    let expected = header.payload_len()?;
    let payload = data.get(botyris::header::HEADER_SIZE..).unwrap_or(&[]);
    if payload.len() != expected {
        return Err(botyris::Error::InvalidPayloadLength {
            expected,
            actual: payload.len(),
        });
    }

    // При шифровании сначала проверяем AEAD-тег, и только потом разбираем пиксели.
    let plaintext = if header.encrypted {
        let password = password.ok_or(botyris::Error::PasswordRequired)?;
        let aad = header.to_bytes()?;
        botyris::encryption::decrypt_payload(payload, password, &header.nonce, &aad)?
    } else {
        payload.to_vec()
    };

    let width = usize::from(header.width);
    let height = usize::from(header.height);
    let pixels = width.checked_mul(height).ok_or(botyris::Error::SizeOverflow)?;
    let channels = pixels
        .checked_mul(CHANNEL_COUNT)
        .ok_or(botyris::Error::SizeOverflow)?;
    let spectral = botyris::bitpack::unpack_channels(&plaintext, header.depth, channels)?;

    Ok(DecodedImage {
        header,
        spectral,
        width,
        height,
        file_size: 0,
    })
}

/// Строит `egui::ColorImage` для отображения.
///
/// `full_render == false` — обычное превью: большие изображения уменьшаются до
/// [`PREVIEW_MAX_SIDE`]. `full_render == true` — рендер без дополнительного
/// уменьшения, но всё равно не выше предела текстуры GPU.
///
/// Возвращает изображение, его размер и признак уменьшения.
pub fn build_color_image(
    decoded: &DecodedImage,
    mask: &[bool; CHANNEL_COUNT],
    max_texture_side: usize,
    full_render: bool,
) -> (ColorImage, [usize; 2], bool) {
    let source_width = decoded.width;
    let source_height = decoded.height;
    let largest = source_width.max(source_height);

    // Предел для текущего режима.
    let cap = if full_render {
        max_texture_side
    } else if largest > LARGE_IMAGE_SIDE {
        max_texture_side.min(PREVIEW_MAX_SIDE)
    } else {
        max_texture_side
    };

    let (target_width, target_height, downscaled) = if largest > cap {
        let scale = largest as f32 / cap as f32;
        (
            ((source_width as f32 / scale).round() as usize).max(1),
            ((source_height as f32 / scale).round() as usize).max(1),
            true,
        )
    } else {
        (source_width, source_height, false)
    };

    let spectral: Cow<'_, [u8]> = if downscaled {
        Cow::Owned(downscale_spectral(
            &decoded.spectral,
            source_width,
            source_height,
            target_width,
            target_height,
        ))
    } else {
        Cow::Borrowed(&decoded.spectral)
    };

    let mut rgba = Vec::with_capacity(target_width * target_height * 4);
    for pixel in 0..target_width * target_height {
        let offset = pixel * CHANNEL_COUNT;
        let mut channels = [0_u8; CHANNEL_COUNT];
        channels.copy_from_slice(&spectral[offset..offset + CHANNEL_COUNT]);
        rgba.extend_from_slice(&reconstruct_rgba(
            &channels,
            decoded.header.depth,
            mask,
        ));
    }

    let image = ColorImage::from_rgba_unmultiplied([target_width, target_height], &rgba);
    (image, [target_width, target_height], downscaled)
}

/// Предельное число пикселей при экспорте, чтобы не исчерпать память.
const MAX_EXPORT_PIXELS: usize = 64_000_000;

/// Экспорт текущего состояния (с учётом маски каналов) в PNG полного размера.
pub fn export_png(
    decoded: &DecodedImage,
    mask: &[bool; CHANNEL_COUNT],
    path: &Path,
) -> Result<(), botyris::Error> {
    let pixels = decoded
        .width
        .checked_mul(decoded.height)
        .ok_or(botyris::Error::SizeOverflow)?;
    if pixels > MAX_EXPORT_PIXELS {
        return Err(botyris::Error::SizeOverflow);
    }

    let mut rgba = Vec::with_capacity(pixels * 4);
    for pixel in 0..decoded.width * decoded.height {
        let offset = pixel * CHANNEL_COUNT;
        let mut channels = [0_u8; CHANNEL_COUNT];
        channels.copy_from_slice(&decoded.spectral[offset..offset + CHANNEL_COUNT]);
        rgba.extend_from_slice(&reconstruct_rgba(
            &channels,
            decoded.header.depth,
            mask,
        ));
    }
    let buffer = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
        decoded.width as u32,
        decoded.height as u32,
        rgba,
    )
    .ok_or_else(|| {
        botyris::Error::InvalidHeader("не удалось создать буфер изображения".into())
    })?;
    buffer.save_with_format(path, image::ImageFormat::Png)?;
    Ok(())
}

/// Уменьшает спектральные каналы бокс-фильтром.
///
/// Используется два прохода (по горизонтали, затем по вертикали), поэтому
/// сложность линейна по числу пикселей и превью не вешает UI даже для
/// файлов вроде 16384×16384. Промежуточный буфер содержит лишь несколько
/// строк, а не всё изображение.
fn downscale_spectral(
    source: &[u8],
    source_width: usize,
    source_height: usize,
    target_width: usize,
    target_height: usize,
) -> Vec<u8> {
    let x_ratio = source_width as f64 / target_width as f64;
    let y_ratio = source_height as f64 / target_height as f64;
    let mut target = vec![0_u8; target_width * target_height * CHANNEL_COUNT];
    let mut temp = Vec::new();

    for y in 0..target_height {
        let y0 = (y as f64 * y_ratio) as usize;
        let y1 = (((y + 1) as f64 * y_ratio).ceil() as usize).min(source_height);
        let rows = y1 - y0;
        if rows == 0 {
            continue;
        }

        // Проход 1: усредняем каждую строку по горизонтали.
        temp.resize(rows * target_width * CHANNEL_COUNT, 0_u8);
        for (row_index, row) in (y0..y1).enumerate() {
            let source_row = row * source_width * CHANNEL_COUNT;
            let target_row = row_index * target_width * CHANNEL_COUNT;
            for x in 0..target_width {
                let x0 = (x as f64 * x_ratio) as usize;
                let x1 = (((x + 1) as f64 * x_ratio).ceil() as usize).min(source_width);

                let mut sums = [0_u32; CHANNEL_COUNT];
                let mut count = 0_u32;
                for column in x0..x1 {
                    let offset = source_row + column * CHANNEL_COUNT;
                    for channel in 0..CHANNEL_COUNT {
                        sums[channel] += source[offset + channel] as u32;
                    }
                    count += 1;
                }

                let offset = target_row + x * CHANNEL_COUNT;
                if count == 0 {
                    continue;
                }
                for channel in 0..CHANNEL_COUNT {
                    temp[offset + channel] = (sums[channel] / count) as u8;
                }
            }
        }

        // Проход 2: усредняем полученные строки по вертикали.
        for x in 0..target_width {
            let mut sums = [0_u32; CHANNEL_COUNT];
            for row_index in 0..rows {
                let offset = row_index * target_width * CHANNEL_COUNT + x * CHANNEL_COUNT;
                for channel in 0..CHANNEL_COUNT {
                    sums[channel] += temp[offset + channel] as u32;
                }
            }
            let offset = (y * target_width + x) * CHANNEL_COUNT;
            for channel in 0..CHANNEL_COUNT {
                target[offset + channel] = (sums[channel] / rows as u32) as u8;
            }
        }
    }
    target
}

/// Шахматный фон для видимости альфа-канала (256×256, клетка 16×16).
pub fn checker_image(theme: Theme) -> ColorImage {
    let (light, dark) = match theme {
        Theme::Dark => (
            egui::Color32::from_rgb(52, 52, 56),
            egui::Color32::from_rgb(38, 38, 42),
        ),
        Theme::Light => (
            egui::Color32::from_rgb(226, 226, 228),
            egui::Color32::from_rgb(198, 198, 202),
        ),
    };
    const CELL: usize = 16;
    const SIZE: usize = 256;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let color = if ((x / CELL) + (y / CELL)) % 2 == 0 {
                light
            } else {
                dark
            };
            rgba.extend_from_slice(&[color.r(), color.g(), color.b(), 255]);
        }
    }
    ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &rgba)
}

/// Переводит ошибку ядра в понятное сообщение для статус-бара.
pub fn error_text(lang: Language, error: &botyris::Error) -> String {
    let key = match error {
        botyris::Error::AuthenticationFailed | botyris::Error::EmptyPassword => "err_password",
        botyris::Error::PasswordRequired => "err_password_required",
        botyris::Error::LegacyFormat => "err_legacy",
        botyris::Error::InvalidHeader(_) | botyris::Error::UnsupportedDepth(_) => "err_unsupported",
        botyris::Error::InvalidPayloadLength { .. }
        | botyris::Error::InvalidChannelCount { .. }
        | botyris::Error::ChannelOutOfRange { .. }
        | botyris::Error::ZeroDimensions => "err_payload",
        botyris::Error::Io(_) | botyris::Error::Image(_) => "err_io",
        botyris::Error::Randomness(_) | botyris::Error::SizeOverflow => "err_unsupported",
    };
    I18n::new(lang).t(key).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checker_has_two_alternating_colors() {
        let image = checker_image(Theme::Dark);
        assert_eq!(image.size, [256, 256]);
        // Клетка 16×16: шахматный порядок должен повторяться через 32 пикселя.
        assert_eq!(image.pixels[0], image.pixels[32]);
        assert_eq!(image.pixels[0], image.pixels[256 * 32]);
        assert_ne!(image.pixels[0], image.pixels[16]);
        assert_ne!(image.pixels[0], image.pixels[256 * 16]);
    }

    #[test]
    fn downscale_reduces_size_and_keeps_range() {
        // 8×8 пикселей, каждый пиксель — значение канала равно x.
        let mut source = Vec::new();
        for _y in 0..8 {
            for x in 0..8 {
                let mut channels = [0_u8; CHANNEL_COUNT];
                channels[0] = (x * 16) as u8;
                source.extend_from_slice(&channels);
            }
        }
        let target = downscale_spectral(&source, 8, 8, 4, 4);
        assert_eq!(target.len(), 4 * 4 * CHANNEL_COUNT);
        assert!(target.iter().all(|&value| value <= 255));
    }
}
