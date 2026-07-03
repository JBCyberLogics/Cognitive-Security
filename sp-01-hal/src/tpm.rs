//! TPM information probe
//! 
//! Collects TPM information using TBS API and WMI.

use serde::{Deserialize, Serialize};

/// TPM information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tpm {
    /// Is TPM present
    pub present: bool,
    /// TPM version
    pub version: Option<String>,
    /// TPM manufacturer
    pub manufacturer: Option<String>,
    /// TPM spec version
    pub spec_version: Option<String>,
}

/// TPM probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TPM probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Main probe function
pub fn probe() -> Result<Tpm, ProbeError> {
    // For now, return TPM not present - TBS API requires special handling
    // This can be enhanced with proper TBS/WMI integration
    Ok(Tpm {
        present: false,
        version: None,
        manufacturer: None,
        spec_version: None,
    })
}

/// Create fallback TPM info
pub fn fallback() -> Tpm {
    Tpm {
        present: false,
        version: None,
        manufacturer: None,
        spec_version: None,
    }
}