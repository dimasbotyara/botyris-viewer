//! Кодирование PNG в файл BYR версии 2.

use crate::{
    bitpack::pack_channels,
    converter::rgba_to_spectral,
    encryption::{encrypt_payload, generate_nonce},
    header::Header,
    Error, Result,
};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    path::Path,
};

/// Преобразует PNG в BYR. Пароль `Some` включает AEAD-шифрование payload.
pub fn encode_png(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    depth: u8,
    password: Option<&str>,
) -> Result<()> {
    let image = image::open(input)?.to_rgba8();
    let (width, height) = image.dimensions();
    let width = u16::try_from(width)
        .map_err(|_| Error::InvalidHeader("ширина превышает 65535".into()))?;
    let height = u16::try_from(height)
        .map_err(|_| Error::InvalidHeader("высота превышает 65535".into()))?;
    let nonce = if password.is_some() {
        Some(generate_nonce()?)
    } else {
        None
    };
    let header = Header::new(depth, width, height, nonce)?;

    let channel_capacity = usize::from(width)
        .checked_mul(usize::from(height))
        .and_then(|pixels| pixels.checked_mul(8))
        .ok_or(Error::SizeOverflow)?;
    let mut channels = Vec::with_capacity(channel_capacity);
    for pixel in image.pixels() {
        channels.extend_from_slice(&rgba_to_spectral(pixel.0, depth)?);
    }
    let mut payload = pack_channels(&channels, depth)?;
    if let Some(password) = password {
        let aad = header.to_bytes()?;
        payload = encrypt_payload(&payload, password, &header.nonce, &aad)?;
    }

    let mut writer = BufWriter::new(File::create(output)?);
    header.write_to(&mut writer)?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(())
}

/// Читает и проверяет заголовок, не загружая payload (для команды info).
pub fn read_header(path: impl AsRef<Path>) -> Result<Header> {
    Header::read_from(BufReader::new(File::open(path)?))
}
