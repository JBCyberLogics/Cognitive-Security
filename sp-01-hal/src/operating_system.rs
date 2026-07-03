//! Operating system information probe
//! 
//! Collects OS information using RtlGetVersion and registry.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::System::SystemInformation::{GetNativeSystemInfo, SYSTEM_INFO};
use windows_sys::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey, HKEY_LOCAL_MACHINE, 
    KEY_READ, REG_SZ, REG_DWORD,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

/// OS information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperatingSystem {
    /// OS product name
    pub name: String,
    /// Kernel version string
    pub kernel_version: String,
    /// Version/release ID
    pub version_id: String,
    /// OS architecture
    pub architecture: String,
    /// System uptime in seconds
    pub uptime_seconds: u64,
}

/// OS probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OS probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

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

/// Get OS name from registry
fn get_os_name() -> Result<String, ProbeError> {
    read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "ProductName",
    )
}

/// Get version ID from registry
fn get_version_id() -> Result<String, ProbeError> {
    // Try DisplayVersion first (Windows 11 style)
    match read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "DisplayVersion",
    ) {
        Ok(v) => return Ok(v),
        Err(_) => {}
    }
    
    // Try ReleaseId (Windows 10 style)
    match read_registry_string(
        HKEY_LOCAL_MACHINE as isize,
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "ReleaseId",
    ) {
        Ok(v) => return Ok(v),
        Err(_) => {}
    }
    
    Ok("Unknown".to_string())
}

/// Get OS architecture
fn get_architecture() -> String {
    let mut sys_info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetNativeSystemInfo(&mut sys_info) };
    
    // wProcessorArchitecture is u16
    let arch = unsafe { sys_info.Anonymous.Anonymous.wProcessorArchitecture };
    match arch as u32 {
        9 => "x86_64".to_string(),      // PROCESSOR_ARCHITECTURE_AMD64
        12 => "aarch64".to_string(),   // PROCESSOR_ARCHITECTURE_ARM64
        0 => "x86".to_string(),         // PROCESSOR_ARCHITECTURE_INTEL
        5 => "arm".to_string(),        // PROCESSOR_ARCHITECTURE_ARM
        _ => "unknown".to_string(),
    }
}

/// Get system uptime in seconds using GetTickCount
fn get_uptime_seconds() -> u64 {
    // GetTickCount returns milliseconds as DWORD
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
    }
    
    let ticks = unsafe { GetTickCount() };
    (ticks as u64) / 1000
}

/// Get kernel version using RtlGetVersion from ntdll
fn get_kernel_version() -> String {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct RTL_OSVERSIONINFOW {
        dwOSVersionInfoSize: u32,
        dwMajorVersion: u32,
        dwMinorVersion: u32,
        dwBuildNumber: u32,
        dwPlatformId: u32,
        szCSDVersion: [u16; 128],
    }
    
    let mut version_info: RTL_OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    version_info.dwOSVersionInfoSize = std::mem::size_of::<RTL_OSVERSIONINFOW>() as u32;
    
    // Try to get RtlGetVersion from ntdll
    type RtlGetVersionFn = unsafe extern "system" fn(*mut RTL_OSVERSIONINFOW) -> i32;
    
    let ntdll_name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    let ntdll = unsafe { GetModuleHandleW(ntdll_name.as_ptr()) };
    
    if ntdll != 0 {
        let proc_name: Vec<u8> = b"RtlGetVersion\0".to_vec();
        let proc = unsafe { GetProcAddress(ntdll, proc_name.as_ptr()) };
        
        if let Some(proc_addr) = proc {
            let rtl_get_version: RtlGetVersionFn = unsafe { std::mem::transmute(proc_addr) };
            let result = unsafe { rtl_get_version(&mut version_info) };
            
            if result == 0 {
                return format!(
                    "{}.{}.{}",
                    version_info.dwMajorVersion,
                    version_info.dwMinorVersion,
                    version_info.dwBuildNumber
                );
            }
        }
    }
    
    // Fallback: return build number from registry
    match read_registry_dword(
        HKEY_LOCAL_MACHINE as isize,
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "CurrentBuild",
    ) {
        Ok(build) => format!("10.0.{}", build),
        Err(_) => "Unknown".to_string(),
    }
}

/// Main probe function
pub fn probe() -> Result<OperatingSystem, ProbeError> {
    let name = get_os_name().unwrap_or_else(|_| "Windows".to_string());
    let kernel_version = get_kernel_version();
    let version_id = get_version_id().unwrap_or_else(|_| "Unknown".to_string());
    let architecture = get_architecture();
    let uptime_seconds = get_uptime_seconds();
    
    Ok(OperatingSystem {
        name,
        kernel_version,
        version_id,
        architecture,
        uptime_seconds,
    })
}

/// Create fallback OS info
pub fn fallback() -> OperatingSystem {
    OperatingSystem {
        name: "Windows".to_string(),
        kernel_version: "Unknown".to_string(),
        version_id: "Unknown".to_string(),
        architecture: "Unknown".to_string(),
        uptime_seconds: 0,
    }
}