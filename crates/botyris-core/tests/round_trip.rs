use botyris::{
    decoder::decode_byr,
    encoder::{encode_png, read_header},
    error::Error,
    header::{HEADER_SIZE, NONCE_SIZE},
};
use image::{ImageBuffer, Rgba};
use std::fs;
use tempfile::tempdir;

#[test]
fn png_byr_png_for_both_depths() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("source.png");
    let image = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(3, 2, |x, y| match (x, y) {
        (0, 0) => Rgba([0, 0, 0, 0]),
        (1, 0) => Rgba([255, 0, 0, 255]),
        (2, 0) => Rgba([0, 255, 0, 127]),
        (0, 1) => Rgba([0, 0, 255, 64]),
        (1, 1) => Rgba([20, 40, 60, 200]),
        _ => Rgba([255, 255, 255, 255]),
    });
    image.save(&input).unwrap();

    for depth in [4, 5] {
        let byr = dir.path().join(format!("sample-{depth}.byr"));
        let output = dir.path().join(format!("decoded-{depth}.png"));
        encode_png(&input, &byr, depth, None).unwrap();
        let header = read_header(&byr).unwrap();
        assert_eq!((header.width, header.height, header.depth), (3, 2, depth));
        assert!(!header.encrypted);
        assert_eq!(header.nonce, [0; NONCE_SIZE]);
        assert_eq!(header.payload_len().unwrap(), 6 * usize::from(depth));
        decode_byr(&byr, &output, None).unwrap();
        let decoded = image::open(output).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (3, 2));
        // Основные RGB- и альфа-каналы восстанавливаются с погрешностью квантования.
        let max_error = if depth == 4 { 8 } else { 7 };
        for (original, restored) in image.pixels().zip(decoded.pixels()) {
            for channel in 0..4 {
                assert!(
                    (i16::from(original[channel]) - i16::from(restored[channel])).abs()
                        <= max_error
                );
            }
        }
    }
}

#[test]
fn encrypted_round_trip_uses_fresh_nonce_and_restores_image() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("source.png");
    let first = dir.path().join("first.byr");
    let second = dir.path().join("second.byr");
    let output = dir.path().join("decoded.png");
    let source = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(2, 2, |x, y| {
        Rgba([x as u8 * 80, y as u8 * 90, 120, 210])
    });
    source.save(&input).unwrap();

    encode_png(&input, &first, 5, Some("a strong test password")).unwrap();
    encode_png(&input, &second, 5, Some("a strong test password")).unwrap();
    let first_bytes = fs::read(&first).unwrap();
    let second_bytes = fs::read(&second).unwrap();
    assert_ne!(first_bytes, second_bytes);
    assert_ne!(&first_bytes[13..25], &second_bytes[13..25]);
    assert_eq!(first_bytes.len(), HEADER_SIZE + 2 * 2 * 5 + 16);

    let error = decode_byr(&first, &output, Some("wrong password")).unwrap_err();
    assert!(matches!(&error, Error::AuthenticationFailed));
    assert_eq!(
        error.to_string(),
        "Ошибка аутентификации: неверный пароль или файл повреждён"
    );
    assert!(!output.exists(), "неверный пароль не должен создавать PNG");

    decode_byr(&first, &output, Some("a strong test password")).unwrap();
    let restored = image::open(output).unwrap().to_rgba8();
    assert_eq!(restored.dimensions(), source.dimensions());
    for (original, decoded) in source.pixels().zip(restored.pixels()) {
        for channel in 0..4 {
            assert!((i16::from(original[channel]) - i16::from(decoded[channel])).abs() <= 7);
        }
    }
}

#[test]
fn tampered_ciphertext_fails_authentication() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("source.png");
    let encrypted = dir.path().join("encrypted.byr");
    let tampered = dir.path().join("tampered.byr");
    let output = dir.path().join("should-not-exist.png");
    ImageBuffer::<Rgba<u8>, Vec<u8>>::from_pixel(1, 1, Rgba([40, 80, 120, 255]))
        .save(&input)
        .unwrap();
    encode_png(&input, &encrypted, 4, Some("secret")).unwrap();

    let mut bytes = fs::read(encrypted).unwrap();
    bytes[HEADER_SIZE] ^= 0x01;
    fs::write(&tampered, bytes).unwrap();
    assert!(matches!(
        decode_byr(&tampered, &output, Some("secret")),
        Err(Error::AuthenticationFailed)
    ));
    assert!(!output.exists());
}

#[test]
fn version_one_is_rejected_with_legacy_format_error() {
    let dir = tempdir().unwrap();
    let legacy = dir.path().join("legacy-v1.byr");
    let mut bytes = [0_u8; 14];
    bytes[..4].copy_from_slice(b"BOTY");
    bytes[4] = 1;
    fs::write(&legacy, bytes).unwrap();
    assert!(matches!(read_header(legacy), Err(Error::LegacyFormat)));
}
