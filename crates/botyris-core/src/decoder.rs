//! Декодирование BYR версии 2 в PNG.

use crate::{
    bitpack::unpack_channels,
    converter::{spectral_to_rgba, SpectralPixel},
    encryption::decrypt_payload,
    header::Header,
    Error, Result,
};
use image::{ImageBuffer, Rgba};
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

/// Декодирует BYR. До успешной проверки AEAD-тега PNG не создаётся.
pub fn decode_byr(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    password: Option<&str>,
) -> Result<()> {
    let mut reader = BufReader::new(File::open(input)?);
    let header = Header::read_from(&mut reader)?;
    let expected_file_payload = header.payload_len()?;
    // Читаем только payload и один дополнительный байт для обнаружения хвоста.
    let mut payload = Vec::new();
    reader
        .take(expected_file_payload as u64 + 1)
        .read_to_end(&mut payload)?;
    if payload.len() != expected_file_payload {
        return Err(Error::InvalidPayloadLength {
            expected: expected_file_payload,
            actual: payload.len(),
        });
    }

    if header.encrypted {
        let password = password.ok_or(Error::PasswordRequired)?;
        let aad = header.to_bytes()?;
        payload = decrypt_payload(&payload, password, &header.nonce, &aad)?;
    }
    let expected_data = header.pixel_data_len()?;
    if payload.len() != expected_data {
        return Err(Error::InvalidPayloadLength {
            expected: expected_data,
            actual: payload.len(),
        });
    }

    let pixel_count = usize::from(header.width)
        .checked_mul(usize::from(header.height))
        .ok_or(Error::SizeOverflow)?;
    let channel_count = pixel_count.checked_mul(8).ok_or(Error::SizeOverflow)?;
    let channels = unpack_channels(&payload, header.depth, channel_count)?;
    let mut image =
        ImageBuffer::<Rgba<u8>, Vec<u8>>::new(u32::from(header.width), u32::from(header.height));
    for (pixel_index, pixel) in image.pixels_mut().enumerate() {
        let start = pixel_index * 8;
        let spectral: SpectralPixel = channels[start..start + 8]
            .try_into()
            .map_err(|_| Error::InvalidChannelCount {
                expected: 8,
                actual: channels.len(),
            })?;
        *pixel = Rgba(spectral_to_rgba(spectral, header.depth)?);
    }
    image.save_with_format(output, image::ImageFormat::Png)?;
    Ok(())
}
