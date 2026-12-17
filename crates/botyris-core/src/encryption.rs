//! AEAD-шифрование payload алгоритмом ChaCha20-Poly1305.

use crate::{Error, Result};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use sha2::{Digest, Sha256};

/// Размер nonce ChaCha20-Poly1305 в байтах.
pub const NONCE_SIZE: usize = 12;

/// Генерирует уникальный для каждого файла криптографически случайный nonce.
pub fn generate_nonce() -> Result<[u8; NONCE_SIZE]> {
    let mut nonce = [0_u8; NONCE_SIZE];
    getrandom::getrandom(&mut nonce).map_err(|error| Error::Randomness(error.to_string()))?;
    Ok(nonce)
}

/// Шифрует данные и возвращает ciphertext с 16-байтным тегом в конце.
/// Заголовок передаётся как AAD, чтобы его подмена также обнаруживалась тегом.
pub fn encrypt_payload(
    plaintext: &[u8],
    password: &str,
    nonce: &[u8; NONCE_SIZE],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let cipher = cipher_for_password(password)?;
    cipher
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| Error::AuthenticationFailed)
}

/// Проверяет AEAD-тег и только после успешной проверки возвращает plaintext.
pub fn decrypt_payload(
    ciphertext_and_tag: &[u8],
    password: &str,
    nonce: &[u8; NONCE_SIZE],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let cipher = cipher_for_password(password)?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext_and_tag,
                aad,
            },
        )
        .map_err(|_| Error::AuthenticationFailed)
}

fn cipher_for_password(password: &str) -> Result<ChaCha20Poly1305> {
    if password.is_empty() {
        return Err(Error::EmptyPassword);
    }
    let key = Sha256::digest(password.as_bytes());
    ChaCha20Poly1305::new_from_slice(&key)
        .map_err(|_| Error::InvalidHeader("не удалось создать ключ ChaCha20-Poly1305".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_decryption_and_authentication() {
        let nonce = [7_u8; NONCE_SIZE];
        let original = b"binary payload";
        let encrypted = encrypt_payload(original, "secret", &nonce, b"header").unwrap();
        assert_ne!(encrypted, original);
        assert_eq!(
            decrypt_payload(&encrypted, "secret", &nonce, b"header").unwrap(),
            original
        );
        assert!(matches!(
            decrypt_payload(&encrypted, "wrong", &nonce, b"header"),
            Err(Error::AuthenticationFailed)
        ));

        let mut tampered = encrypted;
        tampered[0] ^= 1;
        assert!(matches!(
            decrypt_payload(&tampered, "secret", &nonce, b"header"),
            Err(Error::AuthenticationFailed)
        ));
    }

    #[test]
    fn empty_password_is_rejected() {
        assert!(matches!(
            encrypt_payload(b"data", "", &[0; NONCE_SIZE], b"header"),
            Err(Error::EmptyPassword)
        ));
    }
}
