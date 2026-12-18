//! The GitHub "latest release" response.

use serde::Deserialize;

use crate::error::Error;
use crate::version::Version;

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    /// `browser_download_url`.
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    pub html_url: String,
    pub assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

impl Release {
    /// Parses the body of `GET /repos/{owner}/{repo}/releases/latest`.
    pub fn parse(json: &str) -> Result<Self, Error> {
        let raw: RawRelease = serde_json::from_str(json)?;
        Ok(Self {
            version: Version::parse(&raw.tag_name)?,
            tag: raw.tag_name,
            html_url: raw.html_url,
            assets: raw
                .assets
                .into_iter()
                .map(|a| Asset {
                    name: a.name,
                    url: a.browser_download_url,
                    size: a.size,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: &str = include_str!("../tests/latest_release.json");

    #[test]
    fn parses_the_latest_release_fixture() {
        let release = Release::parse(LATEST).unwrap();
        assert_eq!(release.version, Version::new(0, 8, 0));
        assert_eq!(release.tag, "v0.8");
        assert_eq!(
            release.html_url,
            "https://github.com/tagptroll1/foreskin/releases/tag/v0.8"
        );
        let names: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "foreskin-0.8-linux-x86_64.tar.gz",
                "foreskin-0.8-windows-x86_64.zip",
                "foreskin-0.8-windows-x86_64-setup.exe",
            ]
        );
        let zip = &release.assets[1];
        assert_eq!(
            zip.url,
            "https://github.com/tagptroll1/foreskin/releases/download/v0.8/foreskin-0.8-windows-x86_64.zip"
        );
        assert_eq!(zip.size, 23_456_789);
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(matches!(Release::parse("not json"), Err(Error::Json(_))));
        let json = r#"{"tag_name":"nightly","html_url":"u","assets":[]}"#;
        assert!(matches!(Release::parse(json), Err(Error::BadVersion(_))));
    }
}
