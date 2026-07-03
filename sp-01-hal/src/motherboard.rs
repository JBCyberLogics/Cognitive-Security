//! Motherboard information probe
//! 
//! Collects motherboard and BIOS information using registry and system info.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_SZ, REG_DWORD,
};

/// Motherboard information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Motherboard {
    /// Motherboard vendor
    pub vendor: String,
    /// Product name
    pub product_name: String,
    /// Version
    pub version: String,
    /// Serial number
    pub serial_number: String,
    /// BIOS vendor
    pub bios_vendor: String,
    /// BIOS version
    pub bios_version: String,
    /// BIOS release date
    pub bios_release_date: String,
}

/// Motherboard probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Motherboard probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Read a string value from registry
fn read_registry_string(key: isize, subkey: &str, value_name: &str) -> Option<String> {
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
        return None;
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

    if result != 0 || data_type != REG_SZ {
        return None;
    }

    let char_count = (data_size as usize) / 2;
    let value = OsString::from_wide(&data[..char_count.saturating_sub(1)])
        .to_string_lossy()
        .into_owned();
    
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// Read BIOS date from registry (DWORD - seconds since epoch)
fn read_registry_dword(key: isize, subkey: &str, value_name: &str) -> Option<u32> {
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
        return None;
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

    if result != 0 || data_type != REG_DWORD {
        return None;
    }

    Some(data)
}

/// Convert Unix timestamp to date string
fn timestamp_to_date(timestamp: u32) -> String {
    // Windows stores BIOS date as DWORD in format YYYYMMDD
    // Or it could be seconds since epoch
    // Try to detect format
    if timestamp > 19000000 && timestamp < 21000000 {
        // Looks like YYYYMMDD format
        let year = timestamp / 10000;
        let month = (timestamp % 10000) / 100;
        let day = timestamp % 100;
        format!("{:04}-{:02}-{:02}", year, month, day)
    } else {
        // Assume epoch seconds
        let days = timestamp as i64 / 86400;
        let base = chrono::NaiveDate::from_ymd_opt(1970, 1, 1);
        if let Some(base) = base {
            if let Some(date) = base.checked_add_signed(chrono::Duration::days(days)) {
                return date.format("%Y-%m-%d").to_string();
            }
        }
        format!("{}", timestamp)
    }
}

/// Main probe function
pub fn probe() -> Result<Motherboard, ProbeError> {
    // Try to read from registry
    let vendor = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BaseBoardManufacturer",
    ).or_else(|| read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Services\\mssmbios\\Data",
        "BaseBoardManufacturer",
    )).unwrap_or_else(|| "Unknown".to_string());

    let product_name = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BaseBoardProduct",
    ).or_else(|| read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Services\\mssmbios\\Data",
        "BaseBoardProduct",
    )).unwrap_or_else(|| "Unknown".to_string());

    let version = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BaseBoardVersion",
    ).unwrap_or_else(|| "Unknown".to_string());

    let serial_number = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BaseBoardSerialNumber",
    ).or_else(|| read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Control\\SystemInformation",
        "SystemSerialNumber",
    )).unwrap_or_else(|| "Unknown".to_string());

    let bios_vendor = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BIOSVendor",
    ).or_else(|| read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Services\\mssmbios\\Data",
        "BiosVendor",
    )).unwrap_or_else(|| "Unknown".to_string());

    let bios_version = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BIOSVersion",
    ).or_else(|| read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SYSTEM\\CurrentControlSet\\Services\\mssmbios\\Data",
        "BiosVersion",
    )).unwrap_or_else(|| "Unknown".to_string());

    let bios_release_date = read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "HARDWARE\\DESCRIPTION\\System\\BIOS",
        "BIOSReleaseDate",
    ).or_else(|| {
        // Try to convert from SMBIOS date format
        read_registry_dword(
            HKEY_LOCAL_MACHINE as isize,
            "HARDWARE\\DESCRIPTION\\System\\BIOS",
            "SystemBiosDate",
        ).map(timestamp_to_date)
    }).unwrap_or_else(|| "Unknown".to_string());

    Ok(Motherboard {
        vendor,
        product_name,
        version,
        serial_number,
        bios_vendor,
        bios_version,
        bios_release_date,
    })
}

/// Create fallback motherboard info
pub fn fallback() -> Motherboard {
    Motherboard {
        vendor: "Unknown".to_string(),
        product_name: "Unknown".to_string(),
        version: "Unknown".to_string(),
        serial_number: "Unknown".to_string(),
        bios_vendor: "Unknown".to_string(),
        bios_version: "Unknown".to_string(),
        bios_release_date: "Unknown".to_string(),
    }
}