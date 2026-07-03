//! GPU information probe
//! 
//! Collects GPU information using registry.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey, RegEnumKeyExW, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_SZ, REG_QWORD,
};

/// GPU device information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuDevice {
    /// GPU vendor name
    pub vendor: String,
    /// GPU model name
    pub model: String,
    /// PCI address
    pub pcie_address: String,
    /// Driver version
    pub driver: String,
    /// VRAM size in bytes (None if shared memory)
    pub vram_size_bytes: Option<u64>,
}

/// GPU information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gpu {
    /// List of GPU devices
    pub devices: Vec<GpuDevice>,
}

/// GPU probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GPU probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Lookup PCI vendor ID to name
fn lookup_vendor(vendor_id: u32) -> String {
    match vendor_id {
        0x8086 => "Intel".to_string(),
        0x10DE => "NVIDIA".to_string(),
        0x1002 => "AMD".to_string(),
        0x1022 => "AMD".to_string(),
        0x163C => "Intel".to_string(),
        0x8087 => "Intel".to_string(),
        _ => format!("0x{:04X}", vendor_id),
    }
}

/// Read a string value from registry
fn read_registry_string(hkey: isize, subkey: &str, value_name: &str) -> Option<String> {
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_wide: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();
    
    let mut hkey_handle: isize = 0;
    let mut data: [u16; 8192] = [0; 8192];
    let mut data_size: u32 = (data.len() * 2) as u32;
    let mut data_type: u32 = 0;

    let result = unsafe {
        RegOpenKeyExW(hkey, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey_handle)
    };

    if result != 0 {
        return None;
    }

    let result = unsafe {
        RegQueryValueExW(
            hkey_handle,
            value_wide.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            data.as_mut_ptr() as *mut u8,
            &mut data_size,
        )
    };

    unsafe { RegCloseKey(hkey_handle); }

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

/// Read a QWORD value from registry
#[allow(dead_code)]
fn read_registry_qword(hkey: isize, subkey: &str, value_name: &str) -> Option<u64> {
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_wide: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();
    
    let mut hkey_handle: isize = 0;
    let mut data: u64 = 0;
    let mut data_size: u32 = std::mem::size_of::<u64>() as u32;
    let mut data_type: u32 = 0;

    let result = unsafe {
        RegOpenKeyExW(hkey, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey_handle)
    };

    if result != 0 {
        return None;
    }

    let result = unsafe {
        RegQueryValueExW(
            hkey_handle,
            value_wide.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            &mut data as *mut u64 as *mut u8,
            &mut data_size,
        )
    };

    unsafe { RegCloseKey(hkey_handle); }

    if result != 0 || data_type != REG_QWORD {
        return None;
    }

    Some(data)
}

/// Enumerate subkeys under a registry key
fn enumerate_subkeys(hkey: isize, subkey: &str) -> Vec<String> {
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let mut hkey_handle: isize = 0;
    let mut names = Vec::new();

    let result = unsafe {
        RegOpenKeyExW(hkey, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey_handle)
    };

    if result != 0 {
        return names;
    }

    let mut index = 0;
    loop {
        let mut name: [u16; 256] = [0; 256];
        let mut name_len = name.len() as u32;
        let result = unsafe {
            RegEnumKeyExW(
                hkey_handle,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        
        if result != 0 {
            break;
        }
        
        let name_str = OsString::from_wide(&name[..name_len as usize])
            .to_string_lossy()
            .into_owned();
        names.push(name_str);
        index += 1;
    }

    unsafe { RegCloseKey(hkey_handle); }
    names
}

/// Main probe function using registry
pub fn probe() -> Result<Gpu, ProbeError> {
    let mut devices = Vec::new();
    
    // Enumerate video adapters from registry
    let base_key = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let subkeys = enumerate_subkeys(HKEY_LOCAL_MACHINE as isize, base_key);
    
    for subkey in subkeys {
        let full_path = format!("{}\\{}", base_key, subkey);
        
        // Get driver description
        let model = read_registry_string(
            HKEY_LOCAL_MACHINE as isize,
            &full_path,
            "DriverDesc",
        ).unwrap_or_else(|| "Unknown".to_string());
        
        // Get driver version
        let driver = read_registry_string(
            HKEY_LOCAL_MACHINE as isize,
            &full_path,
            "DriverVersion",
        ).unwrap_or_else(|| "Unknown".to_string());
        
        // Get hardware information
        let driver_desc = read_registry_string(
            HKEY_LOCAL_MACHINE as isize,
            &full_path,
            "HardwareInformation.qwMemorySize",
        ).or_else(|| read_registry_string(
            HKEY_LOCAL_MACHINE as isize,
            &full_path,
            "HardwareInformation.MemorySize",
        ));
        
        let vram_size_bytes = driver_desc.and_then(|s| s.parse::<u64>().ok());
        
        // Get device ID for vendor info
        let device_id = read_registry_string(
            HKEY_LOCAL_MACHINE as isize,
            &full_path,
            "MatchingDeviceId",
        ).unwrap_or_default();
        
        // Extract vendor from device ID (e.g., PCI\VEN_8086)
        let vendor = if device_id.contains("VEN_") {
            let parts: Vec<&str> = device_id.split('_').collect();
            if parts.len() > 1 {
                if let Ok(vid) = u32::from_str_radix(parts[1], 16) {
                    lookup_vendor(vid)
                } else {
                    "Unknown".to_string()
                }
            } else {
                "Unknown".to_string()
            }
        } else {
            "Unknown".to_string()
        };
        
        let pcie_address = if device_id.contains("VEN_") {
            device_id.split('\\').nth(1).unwrap_or(&device_id).to_string()
        } else {
            "Unknown".to_string()
        };
        
        devices.push(GpuDevice {
            vendor,
            model,
            pcie_address,
            driver,
            vram_size_bytes,
        });
    }

    Ok(Gpu { devices })
}

/// Create fallback GPU info
pub fn fallback() -> Gpu {
    Gpu {
        devices: Vec::new(),
    }
}