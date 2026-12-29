use std::io::{
    self,
    Read,
};

use serde::{
    Deserialize,
    Serialize,
};
use strum::EnumDiscriminants;

// Constants/Statics
const ZSTD_LEVEL: i32 = 3;

// Enums
#[derive(Debug, EnumDiscriminants)]
#[strum_discriminants(derive(Deserialize, Serialize), name(ContentKind), vis(pub(crate)))]
pub(crate) enum Content {
    Text(String),
}

impl Content {
    pub(crate) fn decompress(kind: ContentKind, compressed: impl Read, max_bytes: u64) -> io::Result<Self> {
        let mut bytes = Vec::new();
        zstd::Decoder::new(compressed)?
            .take(max_bytes + 1)
            .read_to_end(&mut bytes)?;

        if bytes.len() as u64 > max_bytes {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "content is too large"));
        }

        match kind {
            ContentKind::Text => String::from_utf8(bytes).map(Self::Text).map_err(io::Error::other),
        }
    }

    pub(crate) fn compress(&self) -> io::Result<Vec<u8>> {
        match self {
            Self::Text(text) => zstd::encode_all(text.as_bytes(), ZSTD_LEVEL),
        }
    }

    pub(crate) fn size(&self) -> u64 {
        match self {
            Self::Text(text) => text.len() as u64,
        }
    }
}
