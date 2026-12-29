use std::io::{
    Cursor,
    Read,
};

use anyhow::ensure;
use image::{
    DynamicImage,
    ImageDecoder,
    Limits,
    RgbaImage,
    codecs::png::{
        PngDecoder,
        PngEncoder,
    },
};
use serde::{
    Deserialize,
    Serialize,
};
use strum::EnumDiscriminants;

// Constants/Statics
const RGBA_BYTES_PER_PIXEL: u64 = 4;
const ZSTD_LEVEL: i32 = 3;

// Enums
#[derive(EnumDiscriminants, Hash)]
#[strum_discriminants(derive(Deserialize, Serialize), name(ContentKind), vis(pub(crate)))]
pub(crate) enum Content {
    Image(RgbaImage),
    Text(String),
}

impl Content {
    pub(crate) fn decode(kind: ContentKind, encoded: impl Read, max_bytes: u64) -> anyhow::Result<Self> {
        match kind {
            ContentKind::Image => Self::decode_png(read_to_limit(encoded, max_bytes)?, max_bytes),
            ContentKind::Text => {
                let bytes = read_to_limit(zstd::Decoder::new(encoded)?, max_bytes)?;
                Ok(Self::Text(String::from_utf8(bytes)?))
            },
        }
    }

    pub(crate) fn decode_png(png: Vec<u8>, max_bytes: u64) -> anyhow::Result<Self> {
        // Metadata is decompressed before the size check below, and `PngDecoder::new` does not limit it.
        let decoder = PngDecoder::with_limits(Cursor::new(png), Limits::default())?;
        let (width, height) = decoder.dimensions();
        let size = (u64::from(width) * u64::from(height)).saturating_mul(RGBA_BYTES_PER_PIXEL);
        ensure!(size <= max_bytes, "the image is too large");
        Ok(Self::Image(DynamicImage::from_decoder(decoder)?.into_rgba8()))
    }

    pub(crate) fn encode(&self) -> anyhow::Result<Vec<u8>> {
        match self {
            Self::Image(image) => {
                let mut png = Vec::new();
                image.write_with_encoder(PngEncoder::new(&mut png))?;
                Ok(png)
            },
            Self::Text(text) => Ok(zstd::encode_all(text.as_bytes(), ZSTD_LEVEL)?),
        }
    }

    pub(crate) fn size(&self) -> u64 {
        match self {
            Self::Image(image) => image.as_raw().len() as u64,
            Self::Text(text) => text.len() as u64,
        }
    }
}

// Functions
fn read_to_limit(reader: impl Read, max_bytes: u64) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max_bytes + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max_bytes, "the content is too large");
    Ok(bytes)
}
