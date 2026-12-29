use anyhow::{
    Context,
    ensure,
};
use base64::{
    Engine,
    prelude::BASE64_URL_SAFE_NO_PAD,
};
use bytes::Bytes;
use hpke::{
    Deserializable,
    Kem,
    OpModeR,
    OpModeS,
    PskBundle,
    Serializable,
    aead::ChaCha20Poly1305,
    kdf::HkdfSha256,
    kem::XWing,
    single_shot_open,
    single_shot_seal,
};
use serde::{
    Deserialize,
    Serialize,
};

// Constants/Statics
const CONTENT_KEY_INFO: &[u8] = b"rs-clip-bridge/v1/content-key";
const PSK_ID: &[u8] = b"rs-clip-bridge/v1/sync-key";

// Types

/// Random and used for a single message or blob, which is why these can use a fixed nonce.
pub(crate) type ContentKey = [u8; 32];

pub(crate) type PublicKey = <XWing as Kem>::PublicKey;

// Structs

/// A key pair of this device. Past traffic stays unreadable once it is dropped, even if the sync key leaks.
pub(crate) struct KeyPair {
    pub(crate) epoch: u32,
    private_key: <XWing as Kem>::PrivateKey,
    pub(crate) public_key: Bytes,
}

impl KeyPair {
    pub(crate) fn generate(epoch: u32) -> Self {
        let (private_key, public_key) = XWing::gen_keypair();
        Self {
            epoch,
            private_key,
            public_key: public_key.to_bytes().to_vec().into(),
        }
    }
}

/// The keys every device of a room derives from the sync key.
pub(crate) struct RoomKeys {
    hello_key: [u8; 32],
    hpke_psk: [u8; 32],
    pub(crate) room_id: String,
}

impl RoomKeys {
    pub(crate) fn derive(sync_key: &[u8; 32]) -> Self {
        Self {
            hello_key: blake3::derive_key("rs-clip-bridge/v1/hello-key", sync_key),
            hpke_psk: blake3::derive_key("rs-clip-bridge/v1/hpke-psk", sync_key),
            room_id: BASE64_URL_SAFE_NO_PAD.encode(blake3::derive_key("rs-clip-bridge/v1/room-id", sync_key)),
        }
    }

    pub(crate) fn hello_tag(&self, hello: &[u8]) -> blake3::Hash {
        blake3::keyed_hash(&self.hello_key, hello)
    }

    pub(crate) fn open_content_key(
        &self,
        sealed_key: &SealedContentKey,
        key_pair: &KeyPair,
        aad: &[u8],
    ) -> anyhow::Result<ContentKey> {
        let content_key = single_shot_open::<ChaCha20Poly1305, HkdfSha256, XWing>(
            &OpModeR::Psk(self.psk_bundle()),
            &key_pair.private_key,
            &Deserializable::from_bytes(&sealed_key.encapped_key)?,
            CONTENT_KEY_INFO,
            &sealed_key.ciphertext,
            aad,
        )?;

        content_key.as_slice().try_into().context("invalid content key length")
    }

    pub(crate) fn seal_content_key(
        &self,
        content_key: &ContentKey,
        public_key: &PublicKey,
        aad: &[u8],
    ) -> anyhow::Result<SealedContentKey> {
        let (encapped_key, ciphertext) = single_shot_seal::<ChaCha20Poly1305, HkdfSha256, XWing>(
            &OpModeS::Psk(self.psk_bundle()),
            public_key,
            CONTENT_KEY_INFO,
            content_key,
            aad,
        )?;

        Ok(SealedContentKey {
            ciphertext: ciphertext.into(),
            encapped_key: encapped_key.to_bytes().to_vec().into(),
        })
    }

    pub(crate) fn verify_hello(&self, hello: &[u8], tag: &blake3::Hash) -> anyhow::Result<()> {
        // `Hash` compares in constant time.
        ensure!(
            self.hello_tag(hello) == *tag,
            "a hello is not from a device with the same sync key"
        );

        Ok(())
    }

    // Private methods
    fn psk_bundle(&self) -> PskBundle<'_> {
        PskBundle::new(&self.hpke_psk, PSK_ID).expect("the PSK and its ID are not empty")
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct SealedContentKey {
    ciphertext: Bytes,
    encapped_key: Bytes,
}

// Functions
pub(crate) fn parse_public_key(bytes: &[u8]) -> anyhow::Result<PublicKey> {
    Ok(PublicKey::from_bytes(bytes)?)
}
