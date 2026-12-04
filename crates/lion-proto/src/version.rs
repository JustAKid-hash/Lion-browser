use std::{fmt, str::FromStr};

use crate::error::{Error, Result};

/// A `major.minor` protocol version, e.g. `1.0`.
///
/// Ordering is numeric on each component, so `1.2 > 1.10` is false but
/// `1.10 > 1.2` is true — the opposite of string comparison, which is exactly
/// the bug this type exists to prevent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
}

impl Version {
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let (major, minor) = text
            .split_once('.')
            .ok_or_else(|| Error::malformed(format!("version `{text}` is not major.minor")))?;
        let major = major
            .parse::<u16>()
            .map_err(|_| Error::malformed(format!("bad major version in `{text}`")))?;
        let minor = minor
            .parse::<u16>()
            .map_err(|_| Error::malformed(format!("bad minor version in `{text}`")))?;
        Ok(Self { major, minor })
    }

    /// True when a peer speaking `self` can be served by a `local` stack.
    ///
    /// Lion requires an exact match during the handshake. Compatibility is a
    /// deliberate protocol decision, not something left to negotiation.
    pub fn is_compatible_with(self, local: Version) -> bool {
        self == local
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for Version {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        let v = Version::parse("1.3").unwrap();
        assert_eq!(v, Version::new(1, 3));
        assert_eq!(v.to_string(), "1.3");
    }

    #[test]
    fn orders_numerically_not_lexically() {
        assert!(Version::new(1, 10) > Version::new(1, 2));
        assert!(Version::new(2, 0) > Version::new(1, 99));
    }

    #[test]
    fn rejects_junk() {
        assert!(Version::parse("1").is_err());
        assert!(Version::parse("one.zero").is_err());
        assert!(Version::parse("").is_err());
    }

    #[test]
    fn compatibility_is_exact() {
        let local = Version::new(1, 0);
        assert!(Version::new(1, 0).is_compatible_with(local));
        assert!(!Version::new(1, 1).is_compatible_with(local));
        assert!(!Version::new(0, 9).is_compatible_with(local));
    }
}
