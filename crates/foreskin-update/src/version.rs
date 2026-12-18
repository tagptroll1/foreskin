//! Release versions, in the tag format the release CI creates.

use std::fmt;

use crate::error::Error;

/// Field order makes the derived `Ord` the version order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Accepts `0.7.0`, `0.7`, `v0.7` and `v0.7.1`; a missing patch is 0.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let bad = || Error::BadVersion(text.to_string());
        let digits = text.strip_prefix('v').unwrap_or(text);
        let number = |part: &str| -> Result<u32, Error> {
            // `parse` would accept a leading `+`.
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let parts: Vec<&str> = digits.split('.').collect();
        match parts[..] {
            [major, minor] => Ok(Self::new(number(major)?, number(minor)?, 0)),
            [major, minor, patch] => Ok(Self::new(number(major)?, number(minor)?, number(patch)?)),
            _ => Err(bad()),
        }
    }
}

/// The tag: `v0.7`, or `v0.7.1` when the patch isn't 0.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.patch == 0 {
            write!(f, "v{}.{}", self.major, self.minor)
        } else {
            write!(f, "v{}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_spelling() {
        assert_eq!(Version::parse("0.7.0").unwrap(), Version::new(0, 7, 0));
        assert_eq!(Version::parse("0.7").unwrap(), Version::new(0, 7, 0));
        assert_eq!(Version::parse("v0.7").unwrap(), Version::new(0, 7, 0));
        assert_eq!(Version::parse("v0.7.1").unwrap(), Version::new(0, 7, 1));
    }

    #[test]
    fn rejects_bad_input() {
        for text in [
            "",
            "v",
            "0",
            "x.y",
            "0.7.1.2",
            "0.",
            "0..1",
            "0.7.",
            "v-1.2",
            "+1.2",
            "0.7.1-beta",
        ] {
            assert!(Version::parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn orders_numerically() {
        let v = |t| Version::parse(t).unwrap();
        assert!(v("v0.10") > v("v0.9"));
        assert!(v("v0.7.1") > v("v0.7"));
        assert!(v("v1.0") > v("v0.99.9"));
        assert_eq!(v("0.7.0"), v("v0.7"));
    }

    #[test]
    fn displays_as_a_tag() {
        assert_eq!(Version::new(0, 7, 0).to_string(), "v0.7");
        assert_eq!(Version::new(0, 7, 1).to_string(), "v0.7.1");
        assert_eq!(Version::new(1, 0, 0).to_string(), "v1.0");
    }
}
