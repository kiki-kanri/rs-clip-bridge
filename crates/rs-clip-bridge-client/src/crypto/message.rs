use anyhow::Context;
use chacha20poly1305::{
    ChaCha20Poly1305,
    KeyInit,
    Nonce,
    aead::{
        Aead,
        Payload,
    },
};

use super::keys::ContentKey;

// Functions
pub(crate) fn decrypt(key: &ContentKey, ciphertext: &[u8], aad: &[u8]) -> anyhow::Result<Vec<u8>> {
    ChaCha20Poly1305::new(key.into())
        .decrypt(&Nonce::default(), Payload { aad, msg: ciphertext })
        .context("failed to decrypt a message")
}

pub(crate) fn encrypt(key: &ContentKey, plaintext: &[u8], aad: &[u8]) -> anyhow::Result<Vec<u8>> {
    ChaCha20Poly1305::new(key.into())
        .encrypt(&Nonce::default(), Payload { aad, msg: plaintext })
        .context("failed to encrypt a message")
}
