use heapless::Vec;
use serde::{Deserialize, Serialize};

use crate::error::LinkError;
use crate::version::Version;

/// Maximum number of [`Capability`] entries a [`DeviceManifest`] can carry.
pub const MAX_CAPABILITIES: usize = 16;

/// The wire protocol version of this crate.
///
/// This is distinct from a device's [`Version`] `firmware_version` — it
/// identifies the `tpt-e-link` wire format itself. Bump it whenever the
/// framing layer or any [`crate::message::LinkMessage`] payload's serialized
/// layout changes in a way that isn't backward compatible (reordering an
/// enum's variants, removing/retyping a field, etc). A peer that receives a
/// [`DeviceManifest::protocol_version`] different from its own should treat
/// the other side as speaking an incompatible dialect, even if individual
/// frames happen to parse without a CRC or decode error.
pub const PROTOCOL_VERSION: u8 = 1;

/// A feature a device advertises support for on boot.
///
/// `tpt-basestation` dynamically unlocks UI cards based on the capabilities
/// a device reports in its [`DeviceManifest`]. This is a placeholder set;
/// expand as new device features come online.
///
/// # Wire compatibility
///
/// `postcard`/`serde` serialize enums by declaration-order index, not by
/// name. The explicit discriminants below are the actual wire values.
/// **Only ever append new variants at the end, with the next unused
/// discriminant.** Reordering, removing, or renumbering an existing variant
/// silently changes what already-deployed device firmware transmits,
/// breaking the crate's zero-desync guarantee without a compile error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
#[repr(u8)]
pub enum Capability {
    LittleFs = 0,
    Ota = 1,
    BleProvision = 2,
    Wifi = 3,
    Uart = 4,
    I2c = 5,
    Spi = 6,
    Adc = 7,
    Pwm = 8,
    Gpio = 9,
}

/// The target architecture a device's firmware was built for.
///
/// See [`Capability`]'s "Wire compatibility" note: only append new variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
#[repr(u8)]
pub enum Arch {
    Esp32Xtensa = 0,
    Esp32C3RiscV = 1,
    RiscV32 = 2,
    ArmCortexM = 3,
}

/// The capability manifest a device broadcasts on boot.
///
/// When `tpt-basestation` receives this, it dynamically unlocks UI cards
/// based on the `capabilities` array.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DeviceManifest {
    pub device_id: [u8; 8],
    pub firmware_version: Version,
    pub architecture: Arch,
    /// The `tpt-e-link` wire protocol version this manifest was encoded
    /// with. See [`PROTOCOL_VERSION`].
    pub protocol_version: u8,
    pub capabilities: Vec<Capability, MAX_CAPABILITIES>,
}

impl DeviceManifest {
    /// Creates a new manifest with no capabilities and
    /// [`protocol_version`](Self::protocol_version) set to the current
    /// [`PROTOCOL_VERSION`]. Add capabilities with
    /// [`push_capability`](Self::push_capability).
    pub fn new(device_id: [u8; 8], firmware_version: Version, architecture: Arch) -> Self {
        Self {
            device_id,
            firmware_version,
            architecture,
            protocol_version: PROTOCOL_VERSION,
            capabilities: Vec::new(),
        }
    }

    /// Appends a capability, failing with [`LinkError::CapacityExceeded`] if
    /// [`MAX_CAPABILITIES`] is already reached.
    pub fn push_capability(&mut self, capability: Capability) -> Result<(), LinkError> {
        self.capabilities.push(capability).map_err(|_| LinkError::CapacityExceeded)
    }
}
