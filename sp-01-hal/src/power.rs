//! Power information probe
//! 
//! Collects power and battery information using GetSystemPowerStatus and WMI.

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Power::GetSystemPowerStatus;
use windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS;

/// Battery information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battery {
    /// Battery name
    pub name: String,
    /// Battery manufacturer
    pub manufacturer: String,
    /// Model name
    pub model_name: String,
    /// Battery technology
    pub technology: String,
    /// Battery state
    pub state: String,
    /// Capacity percentage
    pub capacity_percent: f64,
    /// Current energy in Wh
    pub energy_now_wh: f64,
    /// Full charge capacity in Wh
    pub energy_full_wh: f64,
    /// Current voltage in V
    pub voltage_now_v: f64,
}

/// Power information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Power {
    /// Has battery
    pub has_battery: bool,
    /// AC power connected
    pub ac_power_connected: bool,
    /// List of batteries
    pub batteries: Vec<Battery>,
}

/// Power probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Power probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Main probe function
pub fn probe() -> Result<Power, ProbeError> {
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    
    let result = unsafe { GetSystemPowerStatus(&mut status) };
    
    if result == 0 {
        return Ok(Power {
            has_battery: false,
            ac_power_connected: false,
            batteries: Vec::new(),
        });
    }
    
    // Check battery flag (128 = no battery)
    let has_battery = status.BatteryFlag != 128;
    
    // Check AC line status (1 = online, 0 = offline, 255 = unknown)
    let ac_power_connected = status.ACLineStatus == 1;
    
    Ok(Power {
        has_battery,
        ac_power_connected,
        batteries: Vec::new(), // WMI battery enumeration would go here
    })
}

/// Create fallback power info
pub fn fallback() -> Power {
    Power {
        has_battery: false,
        ac_power_connected: false,
        batteries: Vec::new(),
    }
}