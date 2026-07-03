//! Storage information probe
//! 
//! Collects storage information using volume APIs.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetVolumeInformationW, GetDriveTypeW,
    GetLogicalDriveStringsW,
};

// Drive type constants
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;

/// Partition information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Partition {
    /// Volume GUID path
    pub name: String,
    /// Size in bytes
    pub size_bytes: u64,
    /// Mount point (drive letter or path)
    pub mount_point: Option<String>,
    /// Filesystem type
    pub filesystem: Option<String>,
}

/// Disk information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Disk {
    /// Disk name (e.g., PhysicalDrive0)
    pub name: String,
    /// Disk model
    pub model: String,
    /// Size in bytes
    pub size_bytes: u64,
    /// Is removable
    pub is_removable: bool,
    /// Is rotational (HDD vs SSD)
    pub is_rotational: bool,
    /// Partitions on this disk
    pub partitions: Vec<Partition>,
}

/// Storage information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Storage {
    /// List of disks
    pub disks: Vec<Disk>,
}

/// Storage probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Storage probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Get partitions for a given drive letter
fn get_partitions_for_drive(drive_letter: char) -> Vec<Partition> {
    let mut partitions = Vec::new();
    
    let drive_path = format!("{}:\\", drive_letter);
    let drive_path_wide: Vec<u16> = drive_path.encode_utf16().chain(std::iter::once(0)).collect();
    
    // Get volume information
    let mut fs_name: [u16; 256] = [0; 256];
    let fs_name_size = fs_name.len() as u32;
    let mut serial: u32 = 0;
    let mut max_comp_len: u32 = 0;
    let mut fs_flags: u32 = 0;
    
    let vol_result = unsafe {
        GetVolumeInformationW(
            drive_path_wide.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            &mut max_comp_len,
            &mut fs_flags,
            fs_name.as_mut_ptr(),
            fs_name_size,
        )
    };
    
    let filesystem = if vol_result != 0 {
        let len = fs_name.iter().position(|&c| c == 0).unwrap_or(fs_name.len());
        Some(OsString::from_wide(&fs_name[..len])
            .to_string_lossy()
            .into_owned())
    } else {
        None
    };
    
    // Get free space
    let mut free_bytes: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    
    unsafe {
        GetDiskFreeSpaceExW(
            drive_path_wide.as_ptr(),
            &mut free_bytes,
            &mut total_bytes,
            &mut total_free,
        )
    };
    
    partitions.push(Partition {
        name: format!("Volume{}", drive_letter),
        size_bytes: total_bytes,
        mount_point: Some(drive_path),
        filesystem,
    });
    
    partitions
}

/// Main probe function
pub fn probe() -> Result<Storage, ProbeError> {
    let mut disks = Vec::new();
    
    // Enumerate drive letters
    let mut drives: [u16; 128] = [0; 128];
    let drive_count = unsafe { GetLogicalDriveStringsW(128, drives.as_mut_ptr()) };
    
    if drive_count > 0 {
        let mut offset = 0usize;
        let mut disk_index = 0u32;
        
        while offset < drive_count as usize {
            let drive_str = unsafe {
                let ptr = drives.as_ptr().add(offset);
                let len = (0..).take_while(|&i| *ptr.add(i) != 0).count();
                std::slice::from_raw_parts(ptr, len)
            };
            
            if !drive_str.is_empty() && drive_str.len() >= 2 {
                let drive_char = char::from_u32(drive_str[0] as u32).unwrap_or('C');
                if drive_str[1] == ':' as u16 {
                    let drive_path = format!("{}:\\", drive_char);
                    let drive_path_wide: Vec<u16> = drive_path.encode_utf16().chain(std::iter::once(0)).collect();
                    
                    // Check drive type
                    let drive_type = unsafe { GetDriveTypeW(drive_path_wide.as_ptr()) };
                    
                    let is_fixed = drive_type == DRIVE_FIXED;
                    let is_removable = drive_type == DRIVE_REMOVABLE;
                    
                    if is_fixed || is_removable {
                        let partitions = get_partitions_for_drive(drive_char);
                        let size_bytes: u64 = partitions.iter().map(|p| p.size_bytes).sum();
                        
                        disks.push(Disk {
                            name: format!("PhysicalDrive{}", disk_index),
                            model: "Unknown".to_string(),
                            size_bytes,
                            is_removable,
                            is_rotational: is_fixed, // Assume fixed = rotational for now
                            partitions,
                        });
                        
                        disk_index += 1;
                    }
                }
            }
            
            // Move to next string
            let next_offset = unsafe {
                let ptr = drives.as_ptr().add(offset);
                (0..).take_while(|&i| *ptr.add(i) != 0).count() + 1
            };
            offset += next_offset;
            
            if offset >= drive_count as usize {
                break;
            }
        }
    }
    
    Ok(Storage { disks })
}

/// Create fallback storage info
pub fn fallback() -> Storage {
    Storage {
        disks: Vec::new(),
    }
}