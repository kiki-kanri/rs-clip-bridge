use std::{
    sync::Arc,
    time::Duration,
};

use bytes::Bytes;
use wsio_client::{
    WsIoClient,
    session::WsIoClientSession,
};

use crate::{
    config::Pairing,
    sync::SyncEngine,
};

// Constants/Statics
const MESSAGE_EVENT: &str = "message";

// Functions
pub(crate) fn new_client(pairing: Pairing, room_id: String, engine: &Arc<SyncEngine>) -> anyhow::Result<WsIoClient> {
    let init_data = (pairing.auth_key, room_id);
    let ready_engine = Arc::clone(engine);
    let client = WsIoClient::builder(&pairing.server_url)?
        // Shorter than the shutdown grace period, so that an unreachable server cannot make the shutdown time out.
        .disconnect_timeout(Duration::from_secs(2))
        .max_reconnect_delay(Duration::from_secs(30))
        .on_session_ready(move |session| Arc::clone(&ready_engine).run_session(session))
        .with_init_handler(move |_, _: Option<()>| std::future::ready(Ok(Some(init_data.clone()))))
        .build()?;

    let engine = Arc::clone(engine);
    client.on(MESSAGE_EVENT, move |session, packet: Arc<Bytes>| {
        let reply = engine.receive(&packet);
        async move {
            match reply {
                Some(reply) => send(&session, &reply).await,
                None => Ok(()),
            }
        }
    });

    Ok(client)
}

/// Unlike [`WsIoClient::emit`], does not send the message after a reconnect.
pub(crate) async fn send(session: &WsIoClientSession, packet: &Bytes) -> anyhow::Result<()> {
    Ok(session.emit(MESSAGE_EVENT, Some(packet)).await?)
}
