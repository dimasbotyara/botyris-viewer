//! Преобразование RGBA в спектральные ROYGCBV+A и обратно.

use crate::{header::validate_depth, Error, Result};

pub type SpectralPixel = [u8; 8];

/// Кодирует RGBA в восемь спектральных каналов с квантованием до указанной глубины.
pub fn rgba_to_spectral(rgba: [u8; 4], depth: u8) -> Result<SpectralPixel> {
    validate_depth(depth)?;
    let [r, g, b, a] = rgba.map(f32::from);
    let levels = ((1_u16 << depth) - 1) as f32;
    let divisor = if depth == 4 { 17.0 } else { 8.0 };
    let raw = [r, r * 0.7 + g * 0.3, r * 0.5 + g * 0.5, g,
        g * 0.5 + b * 0.5, b, b * 0.7 + r * 0.3, a];
    Ok(raw.map(|value| (value / divisor).round().clamp(0.0, levels) as u8))
}

/// Восстанавливает RGBA из спектрального пикселя.
///
/// Каналы R, G и B в кодировке являются исходными RGB-значениями, квантованными
/// отдельно, поэтому проекция на эти три канала — точная обратная операция до
/// неизбежной ошибки квантования. Остальные цветовые каналы — производные и
/// не добавляются повторно, чтобы не менять оттенок и яркость.
pub fn spectral_to_rgba(pixel: SpectralPixel, depth: u8) -> Result<[u8; 4]> {
    validate_depth(depth)?;
    let levels = (1_u16 << depth) - 1;
    if let Some(&value) = pixel.iter().find(|&&value| u16::from(value) > levels) {
        return Err(Error::ChannelOutOfRange { value, depth });
    }
    let multiplier = if depth == 4 { 17_u16 } else { 8_u16 };
    let [r, _, _, g, _, b, _, a] = pixel;
    Ok([r, g, b, a].map(|value| (u16::from(value) * multiplier).min(255) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_matches_spectral_weights_and_quantization() {
        let p = rgba_to_spectral([255, 0, 0, 128], 4).unwrap();
        assert_eq!(p, [15, 11, 8, 0, 0, 0, 5, 8]);
        assert_eq!(spectral_to_rgba(p, 4).unwrap()[3], 136);
    }

    #[test]
    fn primary_channels_are_the_inverse_of_rgb_encoding() {
        let source = [255, 127, 31, 128];
        for depth in [4, 5] {
            let spectral = rgba_to_spectral(source, depth).unwrap();
            let restored = spectral_to_rgba(spectral, depth).unwrap();
            let max_error = if depth == 4 { 8 } else { 7 };
            for (original, decoded) in source.into_iter().zip(restored) {
                assert!((i16::from(original) - i16::from(decoded)).abs() <= max_error);
            }
        }
    }

    #[test]
    fn five_bit_full_scale_decodes_to_largest_representable_value() {
        let spectral = rgba_to_spectral([255; 4], 5).unwrap();
        assert_eq!(spectral_to_rgba(spectral, 5).unwrap(), [248; 4]);
    }

    #[test]
    fn quantization_error_is_bounded_for_every_channel_value() {
        for depth in [4, 5] {
            let max_error = if depth == 4 { 8 } else { 7 };
            for value in 0..=255_u8 {
                let source = [value; 4];
                let restored = spectral_to_rgba(rgba_to_spectral(source, depth).unwrap(), depth).unwrap();
                for decoded in restored {
                    assert!((i16::from(value) - i16::from(decoded)).abs() <= max_error);
                }
            }
        }
    }
}
