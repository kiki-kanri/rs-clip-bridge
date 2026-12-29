//! Encrypts blobs in chunks. Reordered, missing or cut off chunks fail to decrypt.

use std::io::{
    self,
    BufRead,
    Cursor,
    Read,
    Write,
};

use aead_stream::{
    DecryptorBE32,
    EncryptorBE32,
};
use chacha20poly1305::ChaCha20Poly1305;

use super::keys::ContentKey;

// Constants/Statics
pub(crate) const CHUNK_SIZE: usize = 64 * 1024;
const ENCRYPTED_CHUNK_SIZE: usize = CHUNK_SIZE + TAG_SIZE;
const TAG_SIZE: usize = 16;

// Structs
pub(crate) struct DecryptReader<R> {
    chunk: Cursor<Vec<u8>>,
    /// `None` once the last chunk is decrypted.
    decryptor: Option<DecryptorBE32<ChaCha20Poly1305>>,
    inner: R,
}

impl<R: BufRead> DecryptReader<R> {
    pub(crate) fn new(inner: R, key: &ContentKey) -> Self {
        Self {
            chunk: Cursor::default(),
            decryptor: Some(DecryptorBE32::new(key.into(), &[0; 7].into())),
            inner,
        }
    }

    // Private methods
    fn decrypt_next_chunk(&mut self, mut decryptor: DecryptorBE32<ChaCha20Poly1305>) -> io::Result<()> {
        let mut chunk = Vec::with_capacity(ENCRYPTED_CHUNK_SIZE);
        self.inner
            .by_ref()
            .take(ENCRYPTED_CHUNK_SIZE as u64)
            .read_to_end(&mut chunk)?;

        let decrypted = if self.inner.fill_buf()?.is_empty() {
            decryptor.decrypt_last_in_place(&[], &mut chunk)
        } else {
            let decrypted = decryptor.decrypt_next_in_place(&[], &mut chunk);
            self.decryptor = Some(decryptor);
            decrypted
        };

        decrypted.map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "failed to decrypt a blob"))?;
        self.chunk = Cursor::new(chunk);
        Ok(())
    }
}

impl<R: BufRead> Read for DecryptReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            let read = self.chunk.read(buffer)?;
            if read > 0 || buffer.is_empty() {
                return Ok(read);
            }

            let Some(decryptor) = self.decryptor.take() else {
                return Ok(0);
            };

            self.decrypt_next_chunk(decryptor)?;
        }
    }
}

/// Call [`Self::finish`] after the last write; without it the result cannot be decrypted.
pub(crate) struct EncryptWriter<W> {
    chunk: Vec<u8>,
    encryptor: EncryptorBE32<ChaCha20Poly1305>,
    inner: W,
}

impl<W: Write> EncryptWriter<W> {
    pub(crate) fn new(inner: W, key: &ContentKey) -> Self {
        Self {
            chunk: Vec::with_capacity(ENCRYPTED_CHUNK_SIZE),
            encryptor: EncryptorBE32::new(key.into(), &[0; 7].into()),
            inner,
        }
    }

    pub(crate) fn finish(mut self) -> io::Result<()> {
        self.encryptor
            .encrypt_last_in_place(&[], &mut self.chunk)
            .map_err(io::Error::other)?;

        self.inner.write_all(&self.chunk)?;
        self.inner.flush()
    }
}

impl<W: Write> Write for EncryptWriter<W> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        // Only once more data follows, because the last chunk is encrypted differently.
        if self.chunk.len() == CHUNK_SIZE && !buffer.is_empty() {
            self.encryptor
                .encrypt_next_in_place(&[], &mut self.chunk)
                .map_err(io::Error::other)?;

            let written = self.inner.write_all(&self.chunk);
            // Even after an error, because `tar` writes again when it is dropped.
            self.chunk.clear();
            written?;
        }

        let written = buffer.len().min(CHUNK_SIZE - self.chunk.len());
        self.chunk.extend_from_slice(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: ContentKey = [7; 32];

    fn encrypt(plaintext: &[u8]) -> Vec<u8> {
        let mut encrypted = Vec::new();
        let mut writer = EncryptWriter::new(&mut encrypted, &KEY);
        writer.write_all(plaintext).unwrap();
        writer.finish().unwrap();
        encrypted
    }

    fn decrypt(encrypted: &[u8]) -> io::Result<Vec<u8>> {
        let mut plaintext = Vec::new();
        DecryptReader::new(encrypted, &KEY).read_to_end(&mut plaintext)?;
        Ok(plaintext)
    }

    #[test]
    fn round_trips_around_chunk_boundaries() {
        for (size, chunks) in [
            (0, 1),
            (1, 1),
            (CHUNK_SIZE, 1),
            (CHUNK_SIZE + 1, 2),
            (3 * CHUNK_SIZE, 3),
        ] {
            let plaintext: Vec<_> = (0..=250).cycle().take(size).collect();
            let encrypted = encrypt(&plaintext);
            assert_eq!(encrypted.len(), size + chunks * TAG_SIZE);
            assert_eq!(decrypt(&encrypted).unwrap(), plaintext);
        }
    }

    #[test]
    fn rejects_modified_streams() {
        let encrypted = encrypt(&vec![1; 3 * CHUNK_SIZE]);
        let (first, rest) = encrypted.split_at(ENCRYPTED_CHUNK_SIZE);
        let (second, third) = rest.split_at(ENCRYPTED_CHUNK_SIZE);
        let mut flipped = encrypted.clone();
        flipped[ENCRYPTED_CHUNK_SIZE] ^= 1;

        for modified in [
            Vec::new(),
            [first, second].concat(),
            [first, third].concat(),
            [second, first, third].concat(),
            encrypted[..encrypted.len() - 1].to_vec(),
            [&encrypted[..], &[0]].concat(),
            flipped,
        ] {
            assert_eq!(decrypt(&modified).unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }

    #[test]
    fn can_be_written_to_after_an_error() {
        let mut full = [0; 10];
        let mut writer = EncryptWriter::new(&mut full[..], &KEY);
        for _ in 0..2 {
            let error = writer.write_all(&vec![1; 2 * CHUNK_SIZE]).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::WriteZero);
        }
    }
}
