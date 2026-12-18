//! Looks up the latest Foreskin release on GitHub and installs it over the running copy.
//! No UI: the app decides what to show.

mod apply;
mod checksum;
mod error;
mod http;
mod kind;
mod release;
mod swap;
mod version;

pub use apply::{INSTALLER_ARGS, Plan, clean_leftovers};
pub use checksum::{expected_for, sha256_hex, verify_file};
pub use error::Error;
pub use kind::{InstallKind, Os, Probe, asset_for, detect, detect_current};
pub use release::{Asset, Release};
pub use version::Version;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/tagptroll1/foreskin/releases/latest";

/// `Some` only when `release` is newer than `current`.
pub fn newer_than(current: Version, release: Release) -> Option<Release> {
    (release.version > current).then_some(release)
}

/// The latest release if it is newer than `current`.
pub fn check(current: Version) -> Result<Option<Release>, Error> {
    let body = http::get_text(LATEST_RELEASE_URL, "application/vnd.github+json")?;
    let release = Release::parse(&body)?;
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
