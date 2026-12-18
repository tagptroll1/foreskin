//! The crate's network access: one agent setup shared by the release lookup and the downloads.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use crate::error::Error;

const TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = concat!("foreskin/", env!("CARGO_PKG_VERSION"));

fn agent(global_timeout: Option<Duration>) -> ureq::Agent {
    // Deprecated only for lacking post-quantum key exchange, which a few GitHub requests do not
    // need; the alternative provider (aws-lc-rs) would need a C/cmake build.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(global_timeout)
        // A download may take minutes, but a dead connection must still fail.
        .timeout_connect(Some(TIMEOUT))
        .build()
        .into()
}

/// A small text body (the release JSON, `SHA256SUMS`), with the 10 s timeout.
pub(crate) fn get_text(url: &str, accept: &str) -> Result<String, Error> {
    let mut response = agent(Some(TIMEOUT))
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", accept)
        .call()?;
    Ok(response.body_mut().read_to_string()?)
}

/// Streams `url` into `sink` without a total time limit (a download may be slow, not stuck).
pub(crate) fn get_stream<T>(url: &str, sink: impl FnOnce(&mut dyn Read) -> Result<T, Error>) -> Result<T, Error> {
    let mut response = agent(None).get(url).header("User-Agent", USER_AGENT).call()?;
    let mut reader = response.body_mut().as_reader();
    sink(&mut reader)
}
