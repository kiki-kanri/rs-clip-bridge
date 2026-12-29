//! What devices send each other. The server can read hellos and content headers, but not the payload, and can forge none.

use bytes::Bytes;
use serde::{
    Deserialize,
    Serialize,
};

use crate::{
    content::ContentKind,
    crypto::keys::{
        ContentKey,
        SealedContentKey,
    },
};

// Enums
#[derive(Deserialize, Serialize)]
pub(crate) enum Packet {
    Content {
        /// An encoded [`ContentHeader`], authenticated together with both ciphertexts.
        header: Bytes,
        /// One for each of [`ContentHeader::recipients`], in the same order.
        keys: Vec<SealedContentKey>,
        /// An encrypted [`ContentPayload`].
        payload: Bytes,
    },
    Hello {
        /// An encoded [`Hello`].
        hello: Bytes,
        tag: blake3::Hash,
    },
}

#[derive(Deserialize, Serialize)]
pub(crate) enum ContentBody {
    Blob { id: String, key: ContentKey },
    Inline(Bytes),
}

// Structs
#[derive(Deserialize, Serialize)]
pub(crate) struct ContentHeader {
    pub(crate) recipients: Vec<Recipient>,
    pub(crate) version: Version,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct ContentPayload {
    pub(crate) body: ContentBody,
    pub(crate) is_secret: bool,
    pub(crate) kind: ContentKind,
}

/// Random for each run of the client.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub(crate) struct DeviceId(pub(crate) u64);

#[derive(Deserialize, Serialize)]
pub(crate) struct Hello {
    pub(crate) clock: u64,
    pub(crate) device_id: DeviceId,
    /// Counts the key pairs of the device.
    pub(crate) epoch: u32,
    pub(crate) public_key: Bytes,
    pub(crate) wants_reply: bool,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Recipient {
    pub(crate) device_id: DeviceId,
    pub(crate) epoch: u32,
}

/// Orders clipboard changes by comparing the fields in this order. The device ID settles simultaneous changes, so every
/// device ends up with the same content.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub(crate) struct Version {
    pub(crate) clock: u64,
    pub(crate) device_id: DeviceId,
}
