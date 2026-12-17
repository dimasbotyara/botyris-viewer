//! Инспектор каналов ROYGCBV+A.
//!
//! При выключении канала его значение при рендере считается нулём. Чтобы
//! визуально увидеть вклад каждого канала, мы не просто обнуляем его, а
//! восстанавливаем RGBA из оставшихся каналов линейной аппроксимацией.

/// Число каналов на пиксель.
pub const CHANNEL_COUNT: usize = 8;

/// Подписи каналов в порядке формата.
pub const CHANNEL_NAMES: [&str; CHANNEL_COUNT] = ["R", "O", "Y", "G", "C", "B", "V", "A"];

/// Веса обратного преобразования «спектральные каналы → RGBA».
///
/// Кодировка задаёт линейную модель `спектр = M · rgba` (см. `converter.rs`).
/// Матрица `M` — 8×4, поэтому точного обратного преобразования нет. Матрица
/// `W` ниже — псевдообратная (MᵀM)⁻¹Mᵀ: она даёт наилучшее в смысле
/// наименьших квадратов восстановление RGBA и при включённых всех каналах
/// совпадает с исходным RGB.
///
/// Строки: R, G, B, A. Столбцы: R, O, Y, G, C, B, V, A.
pub const RECONSTRUCT_WEIGHTS: [[f32; CHANNEL_COUNT]; 4] = [
    // R = 0.5932·R + 0.3660·O + 0.2146·Y − 0.1641·G − 0.1060·C − 0.0480·B + 0.1443·V
    [
        0.593_199_5,
        0.366_019_52,
        0.214_566_2,
        -0.164_067_12,
        -0.106_043_66,
        -0.048_020_18,
        0.144_345_73,
        0.0,
    ],
    // G = −0.1641·R + 0.0918·O + 0.2624·Y + 0.6888·G + 0.3048·C − 0.0792·B − 0.1046·V
    [
        -0.164_067_12,
        0.091_806_515,
        0.262_388_94,
        0.688_845,
        0.304_837_12,
        -0.079_170_78,
        -0.104_639_68,
        0.0,
    ],
    // B = −0.0480·R − 0.0574·O − 0.0636·Y − 0.0792·G + 0.2564·C + 0.5919·B + 0.3999·V
    [
        -0.048_020_18,
        -0.057_365_36,
        -0.063_595_48,
        -0.079_170_78,
        0.256_356_26,
        0.591_883_3,
        0.399_912_25,
        0.0,
    ],
    // A = A
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
];

/// Восстанавливает RGBA из спектрального пикселя с учётом маски каналов.
///
/// `mask[i] == false` означает, что канал `i` выключен и считается нулём.
/// Значения каналов приводятся к шкале 0–255 множителем 17 (4 бита) или 8 (5 бит).
pub fn reconstruct_rgba(spectral: &[u8; CHANNEL_COUNT], depth: u8, mask: &[bool; CHANNEL_COUNT]) -> [u8; 4] {
    let multiplier = if depth == 4 { 17.0_f32 } else { 8.0_f32 };
    let mut out = [0.0_f32; 4];
    for (channel, weights) in RECONSTRUCT_WEIGHTS.iter().enumerate() {
        let mut sum = 0.0_f32;
        for (index, &weight) in weights.iter().enumerate() {
            if mask[index] {
                sum += weight * (spectral[index] as f32 * multiplier);
            }
        }
        out[channel] = sum;
    }
    out.map(|value| value.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_channels_on_reconstructs_quantized_rgba() {
        // Согласованный пиксель: RGBA [255, 0, 0, 128], глубина 4 бита.
        let spectral = [15, 11, 8, 0, 0, 0, 5, 8];
        let rgba = reconstruct_rgba(&spectral, 4, &[true; 8]);
        assert_eq!(rgba[0], 255);
        assert_eq!(rgba[3], 136);
        assert!(rgba[1] <= 8);
        assert!(rgba[2] <= 8);
    }

    #[test]
    fn disabling_a_channel_changes_the_result() {
        let spectral = [15, 11, 8, 0, 0, 0, 5, 8];
        let all = reconstruct_rgba(&spectral, 4, &[true; 8]);
        let mut mask = [true; 8];
        mask[0] = false; // выключаем R
        let without_r = reconstruct_rgba(&spectral, 4, &mask);
        assert_ne!(all, without_r);
    }

    #[test]
    fn disabling_alpha_makes_pixel_transparent() {
        let spectral = [15, 11, 8, 0, 0, 0, 5, 8];
        let mut mask = [true; 8];
        mask[7] = false;
        assert_eq!(reconstruct_rgba(&spectral, 4, &mask)[3], 0);
    }

    #[test]
    fn disabling_all_channels_gives_black_transparent_pixel() {
        let spectral = [15, 11, 8, 0, 0, 0, 5, 8];
        assert_eq!(reconstruct_rgba(&spectral, 4, &[false; 8]), [0, 0, 0, 0]);
    }

    #[test]
    fn five_bit_consistent_pixel_round_trips() {
        // Согласованный пиксель: RGBA [248, 248, 0, 248], глубина 5 бит.
        let spectral = [31, 31, 31, 31, 16, 0, 9, 31];
        let rgba = reconstruct_rgba(&spectral, 5, &[true; 8]);
        assert!((i32::from(rgba[0]) - 248).abs() <= 2);
        assert!((i32::from(rgba[1]) - 248).abs() <= 2);
        assert!(i32::from(rgba[2]) <= 2);
        assert_eq!(rgba[3], 248);
    }
}
