//! Memory information probe
//! 
//! Collects memory information using GlobalMemoryStatusEx and GetSystemInfo.

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::SystemInformation::{
    GlobalMemoryStatusEx, GetSystemInfo, MEMORYSTATUSEX, SYSTEM_INFO,
};

/// Memory information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    /// Total physical memory in bytes
    pub total_bytes: u64,
    /// Free physical memory in bytes
    pub free_bytes: u64,
    /// Available physical memory in bytes
    pub available_bytes: u64,
    /// Total swap/page file size in bytes
    pub swap_total_bytes: u64,
    /// Free swap/page file in bytes
    pub swap_free_bytes: u64,
    /// System page size in bytes
    pub page_size_bytes: u64,
}

/// Memory probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Memory probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Probe memory information
pub fn probe() -> Result<Memory, ProbeError> {
    // Get memory status using GlobalMemoryStatusEx
    let mut mem_status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem_status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;

    let result = unsafe { GlobalMemoryStatusEx(&mut mem_status) };
    
    if result == 0 {
        return Err(ProbeError("GlobalMemoryStatusEx failed".to_string()));
    }

    // Get system info for page size
    let mut sys_info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetSystemInfo(&mut sys_info) };

    let page_size = sys_info.dwPageSize as u64;

    Ok(Memory {
        total_bytes: mem_status.ullTotalPhys,
        free_bytes: mem_status.ullAvailPhys,
        available_bytes: mem_status.ullAvailPhys,
        swap_total_bytes: mem_status.ullTotalPageFile,
        swap_free_bytes: mem_status.ullAvailPageFile,
        page_size_bytes: page_size,
    })
}

/// Create fallback memory info
pub fn fallback() -> Memory {
    Memory {
        total_bytes: 0,
        free_bytes: 0,
        available_bytes: 0,
        swap_total_bytes: 0,
        swap_free_bytes: 0,
        page_size_bytes: 4096,
    }
}