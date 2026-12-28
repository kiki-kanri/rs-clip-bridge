use std::{
    sync::{
        Arc,
        LazyLock,
    },
    time::Duration,
};

use anyhow::{
    Context,
    bail,
};
use bytes::Bytes;
use wsio_server::{
    WsIoServer,
    connection::WsIoServerConnection,
    request_adapters::tower::layer::WsIoServerLayer,
};

use crate::auth;

// Constants/Statics

/// Bounds how many messages of up to [`MAX_MESSAGE_SIZE`] the server buffers for a slow device.
const MESSAGE_QUEUE_CAPACITY: usize = 32;

/// Clients send content above 1 MiB as a blob; the other 1 MiB leaves room for one sealed content key per device.
const MAX_MESSAGE_SIZE: usize = 2 * 1024 * 1024;

const MESSAGE_EVENT: &str = "message";

pub(crate) static WS_IO_SERVER: LazyLock<WsIoServer> = LazyLock::new(|| {
    WsIoServer::builder()
        .channel_capacity(MESSAGE_QUEUE_CAPACITY)
        // Shorter than the shutdown grace period, so that a sleeping device cannot make the shutdown time out.
        .disconnect_timeout(Duration::from_secs(2))
        .max_outgoing_message_size(MAX_MESSAGE_SIZE)
        .max_pending_event_bytes(MAX_MESSAGE_SIZE)
        .websocket_config_mut(|config| {
            config.max_frame_size = Some(MAX_MESSAGE_SIZE);
            config.max_message_size = Some(MAX_MESSAGE_SIZE);
        })
        .build()
        .expect("failed to build the ws.io server")
});

// Functions
pub(crate) fn init_and_get_tower_layer() -> WsIoServerLayer {
    WS_IO_SERVER
        .new_namespace_builder("/")
        .with_init_response(join_room)
        .register()
        .expect("failed to register the / namespace");

    WS_IO_SERVER.layer()
}

/// Runs before the device is told it is ready, so neither its first message nor the replies are missed.
async fn join_room(connection: Arc<WsIoServerConnection>, init_data: Option<(String, String)>) -> anyhow::Result<()> {
    let (auth_key, room_id) = init_data.context("missing init data")?;
    if !auth::is_authorized(auth_key.as_bytes()) {
        // wsio-server does not log handler errors.
        tracing::warn!(
            component = "ws.io",
            connection_id = connection.id(),
            "authorization failed"
        );

        // The error alone would only close the connection, and the client would keep reconnecting.
        connection.disconnect().await;
        bail!("authorization failed");
    }

    connection.join([room_id.as_str()]);
    connection.on(MESSAGE_EVENT, move |connection, message: Arc<Bytes>| {
        let room = connection.to([room_id.as_str()]);
        async move { Ok(room.emit(MESSAGE_EVENT, Some(message.as_ref())).await?) }
    });

    tracing::info!(component = "ws.io", connection_id = connection.id(), "device joined");
    Ok(())
}
