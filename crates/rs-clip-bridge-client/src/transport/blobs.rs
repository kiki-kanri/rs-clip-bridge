use std::{
    io::{
        self,
        Read,
        Write,
    },
    time::Duration,
};

use anyhow::Context;
use futures_util::{
    StreamExt,
    TryStreamExt,
    stream,
};
use reqwest::{
    Body,
    Client,
    header::{
        HeaderMap,
        HeaderName,
        HeaderValue,
    },
    redirect,
};
use tokio::io::AsyncReadExt;
use tokio_util::{
    io::{
        ReaderStream,
        StreamReader,
        SyncIoBridge,
    },
    sync::CancellationToken,
};
use url::Url;

use crate::{
    config::Pairing,
    crypto::{
        keys::ContentKey,
        stream::{
            CHUNK_SIZE,
            DecryptReader,
            EncryptWriter,
        },
    },
};

// Constants/Statics
const AUTH_KEY_HEADER: &str = "rs-clip-bridge-auth-key";

/// Keeps the server from filling the memory. Its IDs have 32 characters.
const MAX_BLOB_ID_SIZE: u64 = 64;

// Structs

/// Dropping the future of a transfer aborts it.
pub(crate) struct BlobClient {
    client: Client,
    url: Url,
}

impl BlobClient {
    pub(crate) fn new(pairing: &Pairing) -> anyhow::Result<Self> {
        let mut auth_key = HeaderValue::from_bytes(pairing.auth_key.as_bytes())?;
        auth_key.set_sensitive(true);

        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .default_headers(HeaderMap::from_iter([(
                HeaderName::from_static(AUTH_KEY_HEADER),
                auth_key,
            )]))
            // Reqwest would send the auth key along to other hosts.
            .redirect(redirect::Policy::none())
            .build()?;

        // `ws` becomes `http`, and `wss` becomes `https`.
        let url = pairing.server_url.as_str().replacen("ws", "http", 1);
        Ok(Self {
            client,
            url: Url::parse(&url)?.join("blobs")?,
        })
    }

    pub(crate) async fn download<T: Send + 'static>(
        &self,
        id: &str,
        key: &ContentKey,
        read: impl FnOnce(&mut dyn Read) -> anyhow::Result<T> + Send + 'static,
    ) -> anyhow::Result<T> {
        let mut url = self.url.clone();
        // Escapes the ID, which comes from the server and must not lead to other hosts or paths.
        url.path_segments_mut().expect("the URL is hierarchical").push(id);

        let response = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()
            .context("failed to download a blob")?;

        // Dropping this future does not stop the blocking task, so that ends its input instead.
        let dropped = CancellationToken::new();
        let _guard = dropped.clone().drop_guard();
        let body = response
            .bytes_stream()
            .map_err(io::Error::other)
            .take_until(dropped.cancelled_owned());

        let mut reader = DecryptReader::new(SyncIoBridge::new(StreamReader::new(Box::pin(body))), key);
        tokio::task::spawn_blocking(move || read(&mut reader)).await?
    }

    /// Returns the ID of the blob.
    pub(crate) async fn upload(
        &self,
        key: &ContentKey,
        write: impl FnOnce(&mut dyn Write) -> anyhow::Result<()> + Send + 'static,
    ) -> anyhow::Result<String> {
        let (writer, reader) = tokio::io::duplex(CHUNK_SIZE);
        let mut writer = EncryptWriter::new(SyncIoBridge::new(writer), key);
        let write_task = tokio::task::spawn_blocking(move || {
            write(&mut writer)?;
            anyhow::Ok(writer.finish()?)
        });

        // Without this error, the body would end normally and the server would keep an incomplete blob.
        let write_error = stream::once(write_task).filter_map(async |result| {
            let error = result.map_err(anyhow::Error::from).flatten().err()?;
            Some(Err(io::Error::other(error)))
        });

        let response = self
            .client
            .post(self.url.clone())
            .body(Body::wrap_stream(ReaderStream::new(reader).chain(write_error)))
            .send()
            .await?
            .error_for_status()
            .context("failed to upload a blob")?;

        let mut id = String::new();
        StreamReader::new(response.bytes_stream().map_err(io::Error::other))
            .take(MAX_BLOB_ID_SIZE)
            .read_to_string(&mut id)
            .await?;

        Ok(id)
    }
}
