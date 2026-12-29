use std::io::{
    BufReader,
    Read,
    Write,
};

use anyhow::ensure;
use image::{
    DynamicImage,
    ImageDecoder,
    RgbaImage,
    codecs::qoi::{
        QoiDecoder,
        QoiEncoder,
    },
};
use pathkit::Path;
use serde::{
    Deserialize,
    Serialize,
};
use strum::EnumDiscriminants;

mod archive;
pub(crate) mod received_files;

use self::received_files::ReceivedFiles;

// Constants/Statics
const RGBA_BYTES_PER_PIXEL: u64 = 4;
const ZSTD_LEVEL: i32 = 3;

// Enums
#[derive(EnumDiscriminants, Hash)]
#[strum_discriminants(derive(Deserialize, Serialize), name(ContentKind), vis(pub(crate)))]
pub(crate) enum Content {
    /// The files and directories that were copied, not what the directories contain.
    Files(Vec<Path>),
    Image(RgbaImage),
    Text(String),
}

impl Content {
    pub(crate) fn decode(
        kind: ContentKind,
        encoded: impl Read,
        max_bytes: u64,
        received_files: &ReceivedFiles,
    ) -> anyhow::Result<Self> {
        match kind {
            ContentKind::Files => Ok(Self::Files(received_files.unpack(encoded, max_bytes)?)),
            ContentKind::Image => {
                // `QoiDecoder` reads single bytes.
                let decoder = QoiDecoder::new(BufReader::new(zstd::Decoder::new(encoded)?))?;
                let (width, height) = decoder.dimensions();
                let size = u64::from(width) * u64::from(height) * RGBA_BYTES_PER_PIXEL;
                ensure!(size <= max_bytes, "the image is too large");
                Ok(Self::Image(DynamicImage::from_decoder(decoder)?.into_rgba8()))
            },
            ContentKind::Text => {
                let mut text = String::new();
                zstd::Decoder::new(encoded)?
                    .take(max_bytes + 1)
                    .read_to_string(&mut text)?;

                ensure!(text.len() as u64 <= max_bytes, "the text is too large");
                Ok(Self::Text(text))
            },
        }
    }

    pub(crate) fn encode(&self, writer: impl Write) -> anyhow::Result<()> {
        match self {
            Self::Files(paths) => archive::pack(paths, writer),
            Self::Image(image) => {
                let mut encoder = zstd::Encoder::new(writer, ZSTD_LEVEL)?;
                image.write_with_encoder(QoiEncoder::new(&mut encoder))?;
                encoder.finish()?;
                Ok(())
            },
            Self::Text(text) => Ok(zstd::stream::copy_encode(text.as_bytes(), writer, ZSTD_LEVEL)?),
        }
    }

    pub(crate) fn size(&self) -> anyhow::Result<u64> {
        match self {
            Self::Files(paths) => archive::size(paths),
            Self::Image(image) => Ok(image.as_raw().len() as u64),
            Self::Text(text) => Ok(text.len() as u64),
        }
    }
}
