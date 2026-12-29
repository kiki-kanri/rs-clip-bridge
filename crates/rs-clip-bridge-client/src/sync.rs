use std::sync::Arc;

use bytes::Bytes;
use tokio_util::sync::CancellationToken;
use wsio_client::session::WsIoClientSession;

use crate::{
    clipboard::{
        Clipboard,
        ClipboardItem,
    },
    content::{
        Content,
        ContentKind,
    },
    protocol::{
        ContentBody,
        ContentPayload,
    },
    room::{
        KEY_PAIR_ROTATION_INTERVAL,
        Received,
        Room,
    },
    transport,
    transport::blobs::BlobClient,
};

// Constants/Statics

/// Larger contents go through a blob, so they do not hold up the messages behind them.
const MAX_INLINE_ENCODED_SIZE: usize = 1024 * 1024;

// Structs
struct State {
    room: Room,
    session: Option<Arc<WsIoClientSession>>,
    /// Cancelled by the next clipboard change, whether local or remote.
    transfer_token: CancellationToken,
}

impl State {
    /// The transfer has to check its token before it takes effect, under the lock of this state or the clipboard.
    fn spawn_transfer<Fut>(&mut self, transfer: impl FnOnce(CancellationToken) -> Fut)
    where
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.transfer_token.cancel();
        let token = CancellationToken::new();
        self.transfer_token = token.clone();
        let transfer = transfer(token.clone());
        tokio::task::spawn(token.run_until_cancelled_owned(async move {
            if let Err(error) = transfer.await {
                tracing::warn!(component = "sync", error = format_args!("{error:#}"), "transfer failed");
            }
        }));
    }
}

pub(crate) struct SyncEngine {
    blobs: BlobClient,
    clipboard: Arc<Clipboard>,
    max_content_bytes: u64,
    state: parking_lot::Mutex<State>,
}

impl SyncEngine {
    pub(crate) fn new(room: Room, blobs: BlobClient, clipboard: Arc<Clipboard>, max_content_bytes: u64) -> Self {
        Self {
            blobs,
            clipboard,
            max_content_bytes,
            state: parking_lot::Mutex::new(State {
                room,
                session: None,
                transfer_token: CancellationToken::new(),
            }),
        }
    }

    /// Cancels the transfer in progress, even for `None`, a change that is not synced.
    pub(crate) fn handle_local_change(self: &Arc<Self>, item: Option<ClipboardItem>) {
        let mut state = self.state.lock();
        match item {
            Some(item) => state.spawn_transfer(|token| Arc::clone(self).send_item(token, item)),
            None => state.transfer_token.cancel(),
        }
    }

    /// Returns the reply to send, if any.
    pub(crate) fn receive(self: &Arc<Self>, packet: &[u8]) -> Option<Bytes> {
        let mut state = self.state.lock();
        match state.room.receive(packet) {
            Ok(Received::Content(payload)) => {
                state.spawn_transfer(|token| Arc::clone(self).receive_item(token, payload));
                None
            },
            Ok(Received::Hello { reply }) => {
                tracing::info!(component = "sync", "received a key of another device");
                reply
            },
            Ok(Received::Ignored) => {
                tracing::debug!(component = "sync", "ignored a message");
                None
            },
            Err(error) => {
                tracing::warn!(
                    component = "sync",
                    error = format_args!("{error:#}"),
                    "rejected a message"
                );

                None
            },
        }
    }

    /// Announces this device and keeps renewing its key pair. Dropped when the session closes.
    pub(crate) async fn run_session(self: Arc<Self>, session: Arc<WsIoClientSession>) -> anyhow::Result<()> {
        tracing::info!(component = "sync", "connected");
        let hello = {
            let mut state = self.state.lock();
            state.session = Some(Arc::clone(&session));
            state.room.connect()?
        };

        transport::ws_io::send(&session, &hello).await?;
        loop {
            tokio::time::sleep(KEY_PAIR_ROTATION_INTERVAL).await;
            let hello = self.state.lock().room.rotate_key_pair()?;
            transport::ws_io::send(&session, &hello).await?;
        }
    }

    // Private methods
    async fn receive_item(self: Arc<Self>, token: CancellationToken, payload: ContentPayload) -> anyhow::Result<()> {
        let ContentPayload { body, is_secret, kind } = payload;
        let max_bytes = self.max_content_bytes;
        let content = match body {
            ContentBody::Blob { id, key } => {
                self.blobs
                    .download(&id, &key, move |reader| Content::decode(kind, reader, max_bytes))
                    .await?
            },
            ContentBody::Inline(encoded) => {
                tokio::task::spawn_blocking(move || Content::decode(kind, &*encoded, max_bytes)).await??
            },
        };

        tokio::task::spawn_blocking(move || self.clipboard.write(ClipboardItem { content, is_secret }, &token)).await?
    }

    async fn send_item(self: Arc<Self>, token: CancellationToken, item: ClipboardItem) -> anyhow::Result<()> {
        let ClipboardItem { content, is_secret } = item;
        let size = content.size();
        if size > self.max_content_bytes {
            tracing::info!(component = "sync", size, "skipped content that is too large");
            return Ok(());
        }

        if !self.state.lock().room.has_peers() {
            return Ok(());
        }

        let kind = ContentKind::from(&content);
        let encoded = Bytes::from(tokio::task::spawn_blocking(move || content.encode()).await??);
        let body = if encoded.len() > MAX_INLINE_ENCODED_SIZE {
            let key = rand::random();
            let id = self
                .blobs
                .upload(&key, move |writer| writer.write_all(&encoded))
                .await?;

            ContentBody::Blob { id, key }
        } else {
            ContentBody::Inline(encoded)
        };

        let (session, packet) = {
            let mut state = self.state.lock();
            let Some(session) = state.session.clone() else {
                return Ok(());
            };

            // The peers may have changed during the upload.
            if token.is_cancelled() || !state.room.has_peers() {
                return Ok(());
            }

            (session, state.room.seal(&ContentPayload { body, is_secret, kind })?)
        };

        transport::ws_io::send(&session, &packet).await?;
        tracing::debug!(component = "sync", ?kind, size, "sent content");
        Ok(())
    }
}
