use std::time::Duration;

use anyhow::Context;
use bytes::Bytes;
use foldhash::HashMap;

use crate::{
    crypto,
    crypto::keys::{
        KeyPair,
        PublicKey,
        RoomKeys,
        SealedContentKey,
    },
    protocol::{
        ContentHeader,
        ContentPayload,
        DeviceId,
        Hello,
        Packet,
        Recipient,
        Version,
    },
};

// Constants/Statics

/// The replaced key pair is kept for as long again.
pub(crate) const KEY_PAIR_ROTATION_INTERVAL: Duration = Duration::from_mins(10);

// Enums
pub(crate) enum Received {
    Content(ContentPayload),
    Hello { is_new_device: bool, reply: Option<Bytes> },
    Ignored,
}

// Structs
struct Peer {
    epoch: u32,
    public_key: PublicKey,
    received_at: std::time::Instant,
}

/// What this device knows about its room. Does no I/O.
pub(crate) struct Room {
    /// The highest clock seen in the room.
    clock: u64,
    current_version: Version,
    device_id: DeviceId,
    key_pair: KeyPair,
    keys: RoomKeys,
    peers: HashMap<DeviceId, Peer>,
    previous_key_pair: Option<KeyPair>,
}

impl Room {
    pub(crate) fn new(keys: RoomKeys) -> Self {
        let device_id = DeviceId(rand::random());
        Self {
            clock: 0,
            current_version: Version { clock: 0, device_id },
            device_id,
            key_pair: KeyPair::generate(0),
            keys,
            peers: HashMap::default(),
            previous_key_pair: None,
        }
    }

    /// Returns the hello to send. Messages from before the connection can no longer be opened.
    pub(crate) fn connect(&mut self) -> anyhow::Result<Bytes> {
        self.replace_key_pair();
        self.previous_key_pair = None;
        self.hello(true)
    }

    /// Also drops the expired peers, which [`Self::seal`] relies on.
    pub(crate) fn has_peers(&mut self) -> bool {
        // Longer than `KEY_PAIR_ROTATION_INTERVAL`, so only devices that stopped announcing keys expire.
        self.peers
            .retain(|_, peer| peer.received_at.elapsed() < Duration::from_mins(15));

        !self.peers.is_empty()
    }

    pub(crate) fn receive(&mut self, packet: &[u8]) -> anyhow::Result<Received> {
        match rmp_serde::from_slice(packet).context("invalid packet")? {
            Packet::Content { header, keys, payload } => self.receive_content(&header, &keys, &payload),
            Packet::Hello { hello, tag } => {
                self.keys.verify_hello(&hello, &tag)?;
                self.receive_hello(&rmp_serde::from_slice(&hello)?)
            },
        }
    }

    /// Returns the hello to send.
    pub(crate) fn rotate_key_pair(&mut self) -> anyhow::Result<Bytes> {
        self.replace_key_pair();
        self.hello(false)
    }

    /// Encrypts a message to every known peer.
    ///
    /// Its version is only decided here. If it were when the user copies, a slow upload could replace something newer
    /// on other devices, and content that is never sent would make this device ignore their next changes.
    pub(crate) fn seal(&mut self, payload: &ContentPayload) -> anyhow::Result<Bytes> {
        self.clock += 1;
        self.current_version = Version {
            clock: self.clock,
            device_id: self.device_id,
        };

        let header = rmp_serde::to_vec(&ContentHeader {
            recipients: self
                .peers
                .iter()
                .map(|(&device_id, peer)| Recipient {
                    device_id,
                    epoch: peer.epoch,
                })
                .collect(),
            version: self.current_version,
        })?;

        let content_key = rand::random();
        let keys = self
            .peers
            .values()
            .map(|peer| self.keys.seal_content_key(&content_key, &peer.public_key, &header))
            .collect::<anyhow::Result<_>>()?;

        let payload = crypto::message::encrypt(&content_key, &rmp_serde::to_vec(payload)?, &header)?;
        encode_packet(&Packet::Content {
            header: header.into(),
            keys,
            payload: payload.into(),
        })
    }

    pub(crate) fn id(&self) -> &str {
        &self.keys.room_id
    }

    // Private methods
    fn hello(&self, wants_reply: bool) -> anyhow::Result<Bytes> {
        let hello = rmp_serde::to_vec(&Hello {
            clock: self.clock,
            device_id: self.device_id,
            epoch: self.key_pair.epoch,
            public_key: self.key_pair.public_key.clone(),
            wants_reply,
        })?;

        encode_packet(&Packet::Hello {
            tag: self.keys.hello_tag(&hello),
            hello: hello.into(),
        })
    }

    fn receive_content(
        &mut self,
        header: &[u8],
        sealed_keys: &[SealedContentKey],
        payload: &[u8],
    ) -> anyhow::Result<Received> {
        let ContentHeader { recipients, version } = rmp_serde::from_slice(header)?;
        if version <= self.current_version {
            return Ok(Received::Ignored);
        }

        let Some((key_pair, sealed_key)) =
            std::iter::once(&self.key_pair)
                .chain(&self.previous_key_pair)
                .find_map(|key_pair| {
                    let index = recipients.iter().position(|recipient| {
                        recipient.device_id == self.device_id && recipient.epoch == key_pair.epoch
                    })?;

                    Some((key_pair, sealed_keys.get(index)?))
                })
        else {
            return Ok(Received::Ignored);
        };

        let content_key = self.keys.open_content_key(sealed_key, key_pair, header)?;
        let payload = rmp_serde::from_slice(&crypto::message::decrypt(&content_key, payload, header)?)?;

        self.clock = self.clock.max(version.clock);
        self.current_version = version;
        Ok(Received::Content(payload))
    }

    fn receive_hello(&mut self, hello: &Hello) -> anyhow::Result<Received> {
        // Even from a known key, because the clock may have advanced while this device was disconnected.
        self.clock = self.clock.max(hello.clock);

        // The server could replay old hellos, including the ones of this device.
        let known_epoch = self.peers.get(&hello.device_id).map(|peer| peer.epoch);
        if hello.device_id == self.device_id || known_epoch.is_some_and(|epoch| hello.epoch <= epoch) {
            return Ok(Received::Ignored);
        }

        self.peers.insert(
            hello.device_id,
            Peer {
                epoch: hello.epoch,
                public_key: crypto::keys::parse_public_key(&hello.public_key)?,
                received_at: std::time::Instant::now(),
            },
        );

        Ok(Received::Hello {
            is_new_device: known_epoch.is_none(),
            reply: hello.wants_reply.then(|| self.hello(false)).transpose()?,
        })
    }

    fn replace_key_pair(&mut self) {
        let key_pair = KeyPair::generate(self.key_pair.epoch + 1);
        self.previous_key_pair = Some(std::mem::replace(&mut self.key_pair, key_pair));
    }
}

// Functions
fn encode_packet(packet: &Packet) -> anyhow::Result<Bytes> {
    Ok(rmp_serde::to_vec(packet)?.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::ContentKind,
        protocol::ContentBody,
    };

    fn room(sync_key: u8) -> Room {
        Room::new(RoomKeys::derive(&[sync_key; 32]))
    }

    fn payload(text: &'static str) -> ContentPayload {
        ContentPayload {
            body: ContentBody::Inline(Bytes::from_static(text.as_bytes())),
            is_secret: false,
            kind: ContentKind::Text,
        }
    }

    fn send(room: &mut Room, text: &'static str) -> Bytes {
        room.seal(&payload(text)).unwrap()
    }

    /// Returns `None` when the message is ignored.
    fn receive(room: &mut Room, packet: &[u8]) -> anyhow::Result<Option<Bytes>> {
        match room.receive(packet)? {
            Received::Content(ContentPayload {
                body: ContentBody::Inline(text),
                ..
            }) => Ok(Some(text)),
            Received::Ignored => Ok(None),
            _ => panic!("not an inline content"),
        }
    }

    fn receive_hello(room: &mut Room, packet: &[u8]) -> Option<Bytes> {
        match room.receive(packet).unwrap() {
            Received::Hello { reply, .. } => reply,
            _ => panic!("the hello was not accepted"),
        }
    }

    fn connected_pair() -> (Room, Room) {
        let (mut first, mut second) = (room(1), room(1));
        first.connect().unwrap();
        let reply = receive_hello(&mut first, &second.connect().unwrap()).unwrap();
        assert!(receive_hello(&mut second, &reply).is_none());
        (first, second)
    }

    #[test]
    fn exchanges_content_in_both_directions() {
        let (mut first, mut second) = connected_pair();
        let packet = send(&mut first, "one");
        assert_eq!(receive(&mut second, &packet).unwrap().unwrap(), "one");
        let packet = send(&mut second, "two");
        assert_eq!(receive(&mut first, &packet).unwrap().unwrap(), "two");
    }

    #[test]
    fn rejects_devices_with_another_sync_key() {
        let error = room(1).receive(&room(2).connect().unwrap()).err().unwrap();
        assert_eq!(error.to_string(), "a hello is not from a device with the same sync key");
    }

    #[test]
    fn rejects_modified_content_without_changing_state() {
        let (mut first, mut second) = connected_pair();
        let packet = send(&mut first, "one");
        let version = second.current_version;
        // Every fifth byte, because each attempt decapsulates a key.
        for index in (0..packet.len()).step_by(5) {
            let mut modified = packet.to_vec();
            modified[index] ^= 1;
            assert!(!matches!(receive(&mut second, &modified), Ok(Some(_))), "byte {index}");
        }

        assert_eq!((second.current_version, second.clock), (version, 0));
        assert_eq!(receive(&mut second, &packet).unwrap().unwrap(), "one");
    }

    #[test]
    fn ignores_replays_and_reflections() {
        let (mut first, mut second) = connected_pair();
        let old = send(&mut first, "old");
        let new = send(&mut first, "new");
        assert_eq!(receive(&mut second, &new).unwrap().unwrap(), "new");
        assert!(receive(&mut second, &new).unwrap().is_none());
        assert!(receive(&mut second, &old).unwrap().is_none());
        assert!(receive(&mut first, &new).unwrap().is_none());

        let hello = first.rotate_key_pair().unwrap();
        assert!(matches!(first.receive(&hello).unwrap(), Received::Ignored));
        receive_hello(&mut second, &hello);
        assert!(matches!(second.receive(&hello).unwrap(), Received::Ignored));
    }

    #[test]
    fn catches_up_with_changes_missed_while_disconnected() {
        let (mut first, mut second) = connected_pair();
        for _ in 0..3 {
            send(&mut second, "missed");
        }

        let reply = receive_hello(&mut second, &first.connect().unwrap()).unwrap();
        assert!(matches!(first.receive(&reply).unwrap(), Received::Ignored));
        let packet = send(&mut first, "new");
        assert_eq!(receive(&mut second, &packet).unwrap().unwrap(), "new");
    }

    #[test]
    fn simultaneous_changes_settle_on_one() {
        let (mut first, mut second) = connected_pair();
        let from_first = send(&mut first, "first");
        let from_second = send(&mut second, "second");
        let accepted = [
            receive(&mut first, &from_second).unwrap().is_some(),
            receive(&mut second, &from_first).unwrap().is_some(),
        ];

        assert_eq!(accepted.iter().filter(|accepted| **accepted).count(), 1);
        assert_eq!(first.current_version, second.current_version);
    }

    #[test]
    fn keeps_a_replaced_key_pair_for_one_rotation() {
        let (mut first, mut second) = connected_pair();
        let sealed = [
            send(&mut first, "one"),
            send(&mut first, "two"),
            send(&mut first, "three"),
        ];

        second.rotate_key_pair().unwrap();
        assert_eq!(receive(&mut second, &sealed[0]).unwrap().unwrap(), "one");
        second.rotate_key_pair().unwrap();
        assert!(receive(&mut second, &sealed[1]).unwrap().is_none());

        let (mut first, mut second) = connected_pair();
        let sealed = send(&mut first, "one");
        second.connect().unwrap();
        assert!(receive(&mut second, &sealed).unwrap().is_none());
    }
}
