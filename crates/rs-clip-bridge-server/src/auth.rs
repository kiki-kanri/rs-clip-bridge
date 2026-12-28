use std::sync::OnceLock;

use anyhow::ensure;
use kikiutils::env;
use subtle::{
    Choice,
    ConstantTimeEq,
};

// Constants/Statics
const ENV_AUTH_KEYS: &str = "RS_CLIP_BRIDGE_AUTH_KEYS";

static AUTH_KEYS: OnceLock<Vec<String>> = OnceLock::new();

// Functions
pub(crate) fn init_auth_keys() -> anyhow::Result<()> {
    let auth_keys: Vec<_> = env::required(ENV_AUTH_KEYS)?
        .split(',')
        .map(|auth_key| auth_key.trim().to_owned())
        .collect();

    // An empty entry, e.g. from a trailing comma, would let in clients that send an empty key.
    ensure!(
        auth_keys.iter().all(|auth_key| !auth_key.is_empty()),
        "{ENV_AUTH_KEYS} contains an empty key"
    );

    AUTH_KEYS.set(auth_keys).expect("auth keys are initialized once");
    Ok(())
}

pub(crate) fn is_authorized(auth_key: &[u8]) -> bool {
    // Checks every key, so the response time does not reveal the position of the matching one.
    AUTH_KEYS
        .get()
        .expect("auth keys are initialized before serving")
        .iter()
        .fold(Choice::from(0), |matched, expected| {
            matched | expected.as_bytes().ct_eq(auth_key)
        })
        .into()
}
