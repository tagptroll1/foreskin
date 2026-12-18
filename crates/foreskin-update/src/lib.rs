//! Looks up the latest Foreskin release on GitHub. No UI: the app decides what to show.

mod error;
mod release;
mod version;

use std::sync::Arc;
use std::time::Duration;

pub use error::Error;
pub use release::{Asset, Release};
pub use version::Version;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/tagptroll1/foreskin/releases/latest";
const TIMEOUT: Duration = Duration::from_secs(10);

/// The only network access of the crate: the body of the latest release response.
fn fetch_latest() -> Result<String, Error> {
    // Deprecated only for lacking post-quantum key exchange, which one GitHub request does not
    // need; the alternative provider (aws-lc-rs) would need a C/cmake build.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut response = agent
        .get(LATEST_RELEASE_URL)
        .header("User-Agent", concat!("foreskin/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()?;
    Ok(response.body_mut().read_to_string()?)
}

/// `Some` only when `release` is newer than `current`.
pub fn newer_than(current: Version, release: Release) -> Option<Release> {
    (release.version > current).then_some(release)
}

/// The latest release if it is newer than `current`.
pub fn check(current: Version) -> Result<Option<Release>, Error> {
    let release = Release::parse(&fetch_latest()?)?;
    Ok(newer_than(current, release))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        let json = format!(r#"{{"tag_name":"{tag}","html_url":"https://example.invalid/{tag}","assets":[]}}"#);
        Release::parse(&json).unwrap()
    }

    #[test]
    fn only_a_newer_release_is_reported() {
        let current = Version::new(0, 7, 0);
        assert_eq!(newer_than(current, release("v0.7.1")).unwrap().tag, "v0.7.1");
        assert_eq!(newer_than(current, release("v0.8")).unwrap().tag, "v0.8");
        assert!(newer_than(current, release("v0.7")).is_none());
        assert!(newer_than(current, release("v0.6")).is_none());
    }
}
