//! Заголовок версии 2: фиксированные 26 байт с nonce для AEAD.

use crate::{Error, Result};
use std::io::{Read, Write};

pub const HEADER_SIZE: usize = 26;
pub const MAGIC: [u8; 4] = *b"BOTY";
pub const VERSION: u8 = 2;
pub const NONCE_SIZE: usize = 12;
pub const TAG_SIZE: usize = 16;

/// Метаданные файла BYR. Ширина и высота кодируются в big-endian.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub version: u8,
    pub encrypted: bool,
    pub depth: u8,
    pub width: u16,
    pub height: u16,
    pub nonce: [u8; NONCE_SIZE],
}

impl Header {
    /// Создаёт заголовок; `nonce = None` означает незашифрованный файл.
    pub fn new(
        depth: u8,
        width: u16,
        height: u16,
        nonce: Option<[u8; NONCE_SIZE]>,
    ) -> Result<Self> {
        validate_depth(depth)?;
        if width == 0 || height == 0 {
            return Err(Error::ZeroDimensions);
        }
        Ok(Self {
            version: VERSION,
            encrypted: nonce.is_some(),
            depth,
            width,
            height,
            nonce: nonce.unwrap_or([0; NONCE_SIZE]),
        })
    }

    /// Сериализует заголовок ровно в 26 байт. Последний нулевой байт расширения
    /// нужен, потому что перечисленные в описании поля занимают только 25 байт.
    pub fn to_bytes(self) -> Result<[u8; HEADER_SIZE]> {
        validate_depth(self.depth)?;
        if self.version != VERSION {
            return Err(Error::InvalidHeader(format!(
                "неподдерживаемая версия {}",
                self.version
            )));
        }
        if self.width == 0 || self.height == 0 {
            return Err(Error::ZeroDimensions);
        }
        if !self.encrypted && self.nonce != [0; NONCE_SIZE] {
            return Err(Error::InvalidHeader(
                "nonce незашифрованного файла должен состоять из нулей".into(),
            ));
        }

        let mut bytes = [0_u8; HEADER_SIZE];
        bytes[0..4].copy_from_slice(&MAGIC);
        bytes[4] = self.version;
        bytes[5] = u8::from(self.encrypted);
        bytes[6] = self.depth;
        bytes[7..9].copy_from_slice(&self.width.to_be_bytes());
        bytes[9..11].copy_from_slice(&self.height.to_be_bytes());
        // bytes 11..13 — два зарезервированных нулевых байта.
        bytes[13..25].copy_from_slice(&self.nonce);
        // bytes[25] — дополнительный нулевой байт для заявленного размера 26.
        Ok(bytes)
    }

    pub fn write_to<W: Write>(&self, mut writer: W) -> Result<()> {
        writer.write_all(&self.to_bytes()?)?;
        Ok(())
    }

    pub fn read_from<R: Read>(mut reader: R) -> Result<Self> {
        let mut bytes = [0_u8; HEADER_SIZE];
        reader.read_exact(&mut bytes[..5])?;
        if bytes[0..4] != MAGIC {
            return Err(Error::InvalidHeader("неверная сигнатура (ожидалась BOTY)".into()));
        }
        if bytes[4] == 1 {
            return Err(Error::LegacyFormat);
        }
        if bytes[4] != VERSION {
            return Err(Error::InvalidHeader(format!(
                "неподдерживаемая версия {}",
                bytes[4]
            )));
        }
        reader.read_exact(&mut bytes[5..])?;
        if bytes[5] & !1 != 0 {
            return Err(Error::InvalidHeader(format!("неизвестные флаги 0x{:02x}", bytes[5])));
        }
        if bytes[11] != 0 || bytes[12] != 0 || bytes[25] != 0 {
            return Err(Error::InvalidHeader(
                "резервные байты и байт расширения должны быть нулевыми".into(),
            ));
        }
        let depth = bytes[6];
        validate_depth(depth)?;
        let width = u16::from_be_bytes([bytes[7], bytes[8]]);
        let height = u16::from_be_bytes([bytes[9], bytes[10]]);
        if width == 0 || height == 0 {
            return Err(Error::ZeroDimensions);
        }
        let mut nonce = [0_u8; NONCE_SIZE];
        nonce.copy_from_slice(&bytes[13..25]);
        let encrypted = bytes[5] == 1;
        if !encrypted && nonce != [0; NONCE_SIZE] {
            return Err(Error::InvalidHeader(
                "nonce незашифрованного файла должен состоять из нулей".into(),
            ));
        }
        Ok(Self {
            version: bytes[4],
            encrypted,
            depth,
            width,
            height,
            nonce,
        })
    }

    /// Размер пиксельных данных без тега аутентификации.
    pub fn pixel_data_len(&self) -> Result<usize> {
        validate_depth(self.depth)?;
        let bits_per_pixel = usize::from(self.depth)
            .checked_mul(8)
            .ok_or(Error::SizeOverflow)?;
        usize::from(self.width)
            .checked_mul(usize::from(self.height))
            .and_then(|pixels| pixels.checked_mul(bits_per_pixel))
            .map(|bits| bits.div_ceil(8))
            .ok_or(Error::SizeOverflow)
    }

    /// Размер payload в файле, включая AEAD-тег, если включено шифрование.
    pub fn payload_len(&self) -> Result<usize> {
        let data_len = self.pixel_data_len()?;
        if self.encrypted {
            data_len.checked_add(TAG_SIZE).ok_or(Error::SizeOverflow)
        } else {
            Ok(data_len)
        }
    }
}

pub fn validate_depth(depth: u8) -> Result<()> {
    if depth == 4 || depth == 5 {
        Ok(())
    } else {
        Err(Error::UnsupportedDepth(depth))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_round_trip_and_layout() {
        let nonce = [0xAB; NONCE_SIZE];
        let header = Header::new(5, 0x1234, 0x5678, Some(nonce)).unwrap();
        let bytes = header.to_bytes().unwrap();
        assert_eq!(bytes.len(), 26);
        assert_eq!(&bytes[..4], b"BOTY");
        assert_eq!(bytes[4], 2);
        assert_eq!(&bytes[7..11], &[0x12, 0x34, 0x56, 0x78]);
        assert_eq!(&bytes[13..25], &nonce);
        assert_eq!(Header::read_from(&bytes[..]).unwrap(), header);
    }

    #[test]
    fn version_one_is_rejected_explicitly() {
        // Старый заголовок V1 имел 14 байт; версию нужно распознать до чтения V2-полей.
        let mut bytes = [0_u8; 14];
        bytes[..4].copy_from_slice(b"BOTY");
        bytes[4] = 1;
        assert!(matches!(Header::read_from(&bytes[..]), Err(Error::LegacyFormat)));
    }
}
