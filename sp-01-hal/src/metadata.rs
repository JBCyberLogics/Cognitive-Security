//! Probe metadata
//! 
//! Collects timestamp, unique probe ID, boot ID, hostname, and username.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_SZ, REG_DWORD,
};
use windows_sys::Win32::System::SystemInformation::GetComputerNameExW;
use windows_sys::Win32::System::SystemInformation::ComputerNameDnsHostname;

// FFI imports for functions not in windows-sys
#[link(name = "advapi32")]
extern "system" {
    fn GetUserNameW(name: *mut u16, size: *mut u32) -> i32;
}

/// Probe metadata containing identification and timing information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeMetadata {
    /// ISO 8601 timestamp of probe start
    pub timestamp: String,
    /// Unique UUID v7 for this probe instance
    pub probe_id: String,
    /// Boot ID computed from registry values
    pub boot_id: String,
    /// Machine hostname from OS
    pub hostname: String,
    /// Current username from OS
    pub username: String,
}

/// Probe metadata error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProbeError: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Get current timestamp in ISO 8601 format
fn get_timestamp() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Generate a new UUID v7
fn generate_probe_id() -> String {
    Uuid::now_v7().to_string()
}

/// Get hostname using GetComputerNameExW
fn get_hostname() -> Result<String, ProbeError> {
    let mut buffer: [u16; 256] = [0; 256];
    let mut size: u32 = buffer.len() as u32;

    let result = unsafe {
        GetComputerNameExW(
            ComputerNameDnsHostname,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };

    if result != 0 {
        let hostname = OsString::from_wide(&buffer[..size as usize])
            .to_string_lossy()
            .into_owned();
        Ok(hostname)
    } else {
        Err(ProbeError("Failed to get hostname".to_string()))
    }
}

/// Get username using GetUserNameW
fn get_username() -> Result<String, ProbeError> {
    let mut buffer: [u16; 256] = [0; 256];
    let mut size: u32 = buffer.len() as u32;

    let result = unsafe {
        GetUserNameW(buffer.as_mut_ptr(), &mut size)
    };

    if result != 0 {
        // Size includes null terminator
        let username = OsString::from_wide(&buffer[..(size - 1) as usize])
            .to_string_lossy()
            .into_owned();
        Ok(username)
    } else {
        Err(ProbeError("Failed to get username".to_string()))
    }
}

/// Read a string value from registry
fn read_registry_string(key: isize, subkey: &str, value_name: &str) -> Result<String, ProbeError> {
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_wide: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();
    
    let mut hkey: isize = 0;
    let mut data: [u16; 8192] = [0; 8192];
    let mut data_size: u32 = (data.len() * 2) as u32;
    let mut data_type: u32 = 0;

    let result = unsafe {
        RegOpenKeyExW(key, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey)
    };

    if result != 0 {
        return Err(ProbeError(format!("Failed to open registry key: {}", subkey)));
    }

    let result = unsafe {
        RegQueryValueExW(
            hkey,
            value_wide.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            data.as_mut_ptr() as *mut u8,
            &mut data_size,
        )
    };

    unsafe { RegCloseKey(hkey); }

    if result != 0 {
        return Err(ProbeError(format!("Failed to query registry value: {}", value_name)));
    }

    if data_type != REG_SZ {
        return Err(ProbeError(format!("Registry value is not a string: {}", value_name)));
    }

    // Data size is in bytes, convert to u16 count
    let char_count = (data_size as usize) / 2;
    let value = OsString::from_wide(&data[..char_count.saturating_sub(1)])
        .to_string_lossy()
        .into_owned();
    
    Ok(value)
}

/// Read a DWORD value from registry
fn read_registry_dword(key: isize, subkey: &str, value_name: &str) -> Result<u32, ProbeError> {
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_wide: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();
    
    let mut hkey: isize = 0;
    let mut data: u32 = 0;
    let mut data_size: u32 = std::mem::size_of::<u32>() as u32;
    let mut data_type: u32 = 0;

    let result = unsafe {
        RegOpenKeyExW(key, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey)
    };

    if result != 0 {
        return Err(ProbeError(format!("Failed to open registry key: {}", subkey)));
    }

    let result = unsafe {
        RegQueryValueExW(
            hkey,
            value_wide.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_size,
        )
    };

    unsafe { RegCloseKey(hkey); }

    if result != 0 {
        return Err(ProbeError(format!("Failed to query registry value: {}", value_name)));
    }

    if data_type != REG_DWORD {
        return Err(ProbeError(format!("Registry value is not a DWORD: {}", value_name)));
    }

    Ok(data)
}

/// Compute boot ID from registry values
/// Combines page file location with install date
fn compute_boot_id() -> Result<String, ProbeError> {
    // Try to read page file location
    let page_file = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management",
        "ExistingPageFiles",
    ).ok();
    
    // Read install date
    let install_date = read_registry_dword(
        HKEY_LOCAL_MACHINE as isize,
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "InstallDate",
    ).ok();

    // Create a unique boot ID
    let boot_id = format!(
        "{}-{}",
        page_file.unwrap_or_else(|| "unknown".to_string()),
        install_date.unwrap_or(0)
    );

    Ok(boot_id)
}

/// Main probe function
pub fn probe() -> Result<ProbeMetadata, ProbeError> {
    let timestamp = get_timestamp();
    let probe_id = generate_probe_id();
    let boot_id = compute_boot_id()?;
    let hostname = get_hostname().unwrap_or_else(|_| "Unknown".to_string());
    let username = get_username().unwrap_or_else(|_| "Unknown".to_string());

    Ok(ProbeMetadata {
        timestamp,
        probe_id,
        boot_id,
        hostname,
        username,
    })
}

/// Create fallback metadata when probing fails
pub fn fallback() -> ProbeMetadata {
    ProbeMetadata {
        timestamp: chrono::Utc::now().to_rfc3339(),
        probe_id: Uuid::now_v7().to_string(),
        boot_id: "fallback".to_string(),
        hostname: "Unknown".to_string(),
        username: "Unknown".to_string(),
    }
}