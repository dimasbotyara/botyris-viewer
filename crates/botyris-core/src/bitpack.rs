//! Плотная упаковка 8 каналов на пиксель: от старшего бита к младшему.

use crate::{header::validate_depth, Error, Result};

/// Упаковывает последовательность каналов в поток битов (MSB-first).
/// Для 4 бит каналы пары занимают один байт, для 5 бит поток непрерывен.
pub fn pack_channels(channels: &[u8], depth: u8) -> Result<Vec<u8>> {
    validate_depth(depth)?;
    if channels.len() % 8 != 0 {
        return Err(Error::InvalidChannelCount { expected: channels.len().div_ceil(8) * 8, actual: channels.len() });
    }
    let max = (1_u8 << depth) - 1;
    let bit_len = channels.len().checked_mul(usize::from(depth)).ok_or(Error::SizeOverflow)?;
    let mut packed = vec![0_u8; bit_len.div_ceil(8)];
    let mut bit_position = 0_usize;
    for &value in channels {
        if value > max {
            return Err(Error::ChannelOutOfRange { value, depth });
        }
        for shift in (0..depth).rev() {
            if value & (1 << shift) != 0 {
                packed[bit_position / 8] |= 1 << (7 - bit_position % 8);
            }
            bit_position += 1;
        }
    }
    Ok(packed)
}

/// Распаковывает ровно `channel_count` значений из потока.
pub fn unpack_channels(bytes: &[u8], depth: u8, channel_count: usize) -> Result<Vec<u8>> {
    validate_depth(depth)?;
    let expected_bits = channel_count.checked_mul(usize::from(depth)).ok_or(Error::SizeOverflow)?;
    let expected_bytes = expected_bits.div_ceil(8);
    if bytes.len() != expected_bytes {
        return Err(Error::InvalidPayloadLength { expected: expected_bytes, actual: bytes.len() });
    }
    let mut channels = Vec::with_capacity(channel_count);
    let mut bit_position = 0_usize;
    for _ in 0..channel_count {
        let mut value = 0_u8;
        for _ in 0..depth {
            let bit = (bytes[bit_position / 8] >> (7 - bit_position % 8)) & 1;
            value = (value << 1) | bit;
            bit_position += 1;
        }
        channels.push(value);
    }
    Ok(channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_for_both_depths() {
        for depth in [4, 5] {
            let max = (1_u8 << depth) - 1;
            let values: Vec<_> = (0..80).map(|i| ((i * 7) as u8) & max).collect();
            let packed = pack_channels(&values, depth).unwrap();
            assert_eq!(packed.len(), values.len() * usize::from(depth) / 8);
            assert_eq!(unpack_channels(&packed, depth, values.len()).unwrap(), values);
        }
    }

    #[test]
    fn five_bit_layout_is_contiguous() {
        let values = [31, 0, 1, 2, 3, 4, 5, 6];
        let bytes = pack_channels(&values, 5).unwrap();
        assert_eq!(bytes.len(), 5);
        assert_eq!(unpack_channels(&bytes, 5, 8).unwrap(), values);
    }
}
