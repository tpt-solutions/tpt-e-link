use core::fmt;

use serde::{Deserialize, Serialize};

/// A fixed-width, zero-alloc replacement for `semver::Version`.
///
/// The full semver spec (pre-release tags, build metadata) is unnecessary for
/// firmware versioning on constrained devices, so this crate uses a plain
/// `major.minor.patch` triple that serializes to a constant 3 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Version {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl Version {
    /// Creates a new [`Version`].
    pub const fn new(major: u8, minor: u8, patch: u8) -> Self {
        Self { major, minor, patch }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
