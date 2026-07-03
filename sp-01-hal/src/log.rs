//! Probe execution log
//! 
//! Tracks probe duration, errors, and warnings during system probing.

use serde::{Deserialize, Serialize};

/// Probe execution log containing timing and error information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeLog {
    /// Duration of the probe in milliseconds
    pub duration_ms: u64,
    /// List of error messages from failed subsystems
    pub errors: Vec<String>,
    /// List of warning messages from partially failed subsystems
    pub warnings: Vec<String>,
}

impl ProbeLog {
    /// Create an empty probe log (for fallback scenarios)
    pub fn empty() -> Self {
        Self {
            duration_ms: 0,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }
}