use std::{
    io::{
        Read,
        Write,
    },
    sync::Arc,
};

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
        received_files::ReceivedFiles,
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

/// Larger contents go through a blob, so they do not hold up the messages behind them. Has to stay well below
/// `MAX_MESSAGE_SIZE` of the server.
const MAX_INLINE_SIZE: usize = 1024 * 1024;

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
    received_files: ReceivedFiles,
    state: parking_lot::Mutex<State>,
}

impl SyncEngine {
    pub(crate) fn new(
        room: Room,
        blobs: BlobClient,
        clipboard: Arc<Clipboard>,
        received_files: ReceivedFiles,
        max_content_bytes: u64,
    ) -> Self {
        Self {
            blobs,
            clipboard,
            max_content_bytes,
            received_files,
            state: parking_lot::Mutex::new(State {
                room,
                session: None,
                transfer_token: CancellationToken::new(),
            }),
        }
    }

    /// Ignores received files. Any other change cancels the transfer in progress, even `None`, which is not synced.
    pub(crate) fn handle_local_change(self: &Arc<Self>, item: Option<ClipboardItem>) {
        if let Some(ClipboardItem {
            content: Content::Files(paths),
            ..
        }) = &item
            && self.received_files.contains(paths)
        {
            return;
        }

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
            Ok(Received::Hello { is_new_device, reply }) => {
                if is_new_device {
                    tracing::info!(component = "sync", "found another device");
                }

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
        let hello = {
            let mut state = self.state.lock();
            tracing::info!(component = "sync", room_id = state.room.id(), "connected");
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
        let engine = Arc::clone(&self);
        let decode = move |encoded: &mut dyn Read| {
            Content::decode(kind, encoded, engine.max_content_bytes, &engine.received_files)
        };

        let content = match body {
            ContentBody::Blob { id, key } => self.blobs.download(&id, &key, decode).await?,
            ContentBody::Inline(encoded) => tokio::task::spawn_blocking(move || decode(&mut &*encoded)).await??,
        };

        tokio::task::spawn_blocking(move || self.clipboard.write(ClipboardItem { content, is_secret }, &token))
            .await??;

        tracing::debug!(component = "sync", ?kind, "received content");
        Ok(())
    }

    async fn send_item(self: Arc<Self>, token: CancellationToken, item: ClipboardItem) -> anyhow::Result<()> {
        let ClipboardItem { content, is_secret } = item;
        let can_send = {
            let mut state = self.state.lock();
            state.session.as_ref().is_some_and(|session| session.is_ready()) && state.room.has_peers()
        };

        if !can_send {
            tracing::info!(
                component = "sync",
                "not sent, because this device is offline or no other device is connected"
            );

            return Ok(());
        }

        let kind = ContentKind::from(&content);
        let (content, size) = tokio::task::spawn_blocking(move || content.size().map(|size| (content, size))).await??;

        if size > self.max_content_bytes {
            tracing::info!(component = "sync", ?kind, size, "skipped content that is too large");
            return Ok(());
        }

        // Large files are not read into memory.
        let body = if kind == ContentKind::Files && size > MAX_INLINE_SIZE as u64 {
            self.upload(move |writer| content.encode(writer)).await?
        } else {
            let encoded = tokio::task::spawn_blocking(move || {
                let mut encoded = Vec::new();
                content.encode(&mut encoded).map(|()| encoded)
            })
            .await??;

            if encoded.len() > MAX_INLINE_SIZE {
                self.upload(move |writer| Ok(writer.write_all(&encoded)?)).await?
            } else {
                ContentBody::Inline(encoded.into())
            }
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

    async fn upload(
        &self,
        write: impl FnOnce(&mut dyn Write) -> anyhow::Result<()> + Send + 'static,
    ) -> anyhow::Result<ContentBody> {
        let key = rand::random();
        let id = self.blobs.upload(&key, write).await?;
        Ok(ContentBody::Blob { id, key })
    }
}
