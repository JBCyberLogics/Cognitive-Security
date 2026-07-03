//! CPU information probe
//! 
//! Collects CPU information using CPUID instructions and Windows APIs.

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetNativeSystemInfo, 
    GetSystemInfo, SYSTEM_INFO,
};
use windows_sys::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
};

// Constants for GetLogicalProcessorInformationEx
const RELATION_PROCESSOR_CORE: i32 = 0;
const RELATION_CACHE: i32 = 1;

/// CPU information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu {
    /// CPU vendor ID string (from CPUID)
    pub vendor_id: String,
    /// CPU model name (from CPUID)
    pub model_name: String,
    /// CPU architecture (x86_64, aarch64, x86)
    pub architecture: String,
    /// Number of physical cores
    pub physical_cores: u32,
    /// Number of logical cores
    pub logical_cores: u32,
    /// Maximum frequency in MHz
    pub max_frequency_mhz: f64,
    /// L1 cache size in KB
    pub cache_l1_kb: u32,
    /// L2 cache size in KB
    pub cache_l2_kb: u32,
    /// L3 cache size in KB
    pub cache_l3_kb: u32,
    /// CPU feature flags
    pub features: Vec<String>,
}

/// CPU probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CPU probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Execute CPUID instruction and return registers
#[inline(always)]
unsafe fn cpuid(eax: u32, ecx: u32) -> core::arch::x86_64::CpuidResult {
    core::arch::x86_64::__cpuid_count(eax, ecx)
}

/// Get CPU vendor ID using CPUID leaf 0
fn get_vendor_id() -> String {
    let result = unsafe { cpuid(0, 0) };
    
    // Vendor ID is in EBX, ECX, EDX (12 bytes)
    let mut bytes = [0u8; 12];
    bytes[0..4].copy_from_slice(&result.ebx.to_le_bytes());
    bytes[4..8].copy_from_slice(&result.ecx.to_le_bytes());
    bytes[8..12].copy_from_slice(&result.edx.to_le_bytes());
    
    // Convert to string, removing null bytes
    let s = String::from_utf8_lossy(&bytes);
    s.trim().to_string()
}

/// Get CPU model name using CPUID leaves 0x80000002-0x80000004
fn get_model_name() -> String {
    let mut name = String::new();
    
    for leaf in 0x80000002u32..=0x80000004 {
        let result = unsafe { cpuid(leaf, 0) };
        
        // Each leaf returns 16 bytes of name
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&result.eax.to_le_bytes());
        bytes[4..8].copy_from_slice(&result.ebx.to_le_bytes());
        bytes[8..12].copy_from_slice(&result.ecx.to_le_bytes());
        bytes[12..16].copy_from_slice(&result.edx.to_le_bytes());
        
        let s = String::from_utf8_lossy(&bytes);
        name.push_str(s.trim());
    }
    
    name.trim().to_string()
}

/// Get CPU architecture from GetNativeSystemInfo
fn get_architecture() -> String {
    let mut sys_info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetNativeSystemInfo(&mut sys_info) };
    
    // wProcessorArchitecture is u16
    let arch = unsafe { sys_info.Anonymous.Anonymous.wProcessorArchitecture };
    match arch as u32 {
        9 => "x86_64".to_string(),      // PROCESSOR_ARCHITECTURE_AMD64
        12 => "aarch64".to_string(),   // PROCESSOR_ARCHITECTURE_ARM64
        0 => "x86".to_string(),        // PROCESSOR_ARCHITECTURE_INTEL
        5 => "arm".to_string(),        // PROCESSOR_ARCHITECTURE_ARM
        _ => "unknown".to_string(),
    }
}

/// Get number of logical cores using GetSystemInfo
fn get_logical_cores() -> u32 {
    let mut sys_info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetSystemInfo(&mut sys_info) };
    sys_info.dwNumberOfProcessors
}

/// Get max frequency from registry
fn get_max_frequency() -> f64 {
    let subkey = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
    let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let value_name = "~MHz";
    let value_wide: Vec<u16> = value_name.encode_utf16().chain(std::iter::once(0)).collect();
    
    let mut hkey: isize = 0;
    let mut data: u32 = 0;
    let mut data_size: u32 = std::mem::size_of::<u32>() as u32;
    let mut data_type: u32 = 0;
    
    let result = unsafe {
        RegOpenKeyExW(HKEY_LOCAL_MACHINE as isize, subkey_wide.as_ptr(), 0, KEY_READ, &mut hkey)
    };
    
    if result != 0 {
        return 0.0;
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
        return 0.0;
    }
    
    data as f64
}

/// Get CPU features using CPUID
fn get_cpu_features() -> Vec<String> {
    let mut features = Vec::new();
    
    // CPUID leaf 1 - Basic features
    let result1 = unsafe { cpuid(1, 0) };
    
    // EDX features (leaf 1)
    if result1.edx & (1 << 0) != 0 { features.push("fpu".to_string()); }
    if result1.edx & (1 << 1) != 0 { features.push("vme".to_string()); }
    if result1.edx & (1 << 2) != 0 { features.push("de".to_string()); }
    if result1.edx & (1 << 3) != 0 { features.push("pse".to_string()); }
    if result1.edx & (1 << 4) != 0 { features.push("tsc".to_string()); }
    if result1.edx & (1 << 5) != 0 { features.push("msr".to_string()); }
    if result1.edx & (1 << 6) != 0 { features.push("pae".to_string()); }
    if result1.edx & (1 << 7) != 0 { features.push("mce".to_string()); }
    if result1.edx & (1 << 8) != 0 { features.push("cx8".to_string()); }
    if result1.edx & (1 << 9) != 0 { features.push("apic".to_string()); }
    if result1.edx & (1 << 11) != 0 { features.push("sep".to_string()); }
    if result1.edx & (1 << 12) != 0 { features.push("mtrr".to_string()); }
    if result1.edx & (1 << 13) != 0 { features.push("pge".to_string()); }
    if result1.edx & (1 << 14) != 0 { features.push("mca".to_string()); }
    if result1.edx & (1 << 15) != 0 { features.push("cmov".to_string()); }
    if result1.edx & (1 << 16) != 0 { features.push("pat".to_string()); }
    if result1.edx & (1 << 17) != 0 { features.push("pse36".to_string()); }
    if result1.edx & (1 << 18) != 0 { features.push("psn".to_string()); }
    if result1.edx & (1 << 19) != 0 { features.push("clfsh".to_string()); }
    if result1.edx & (1 << 21) != 0 { features.push("mmx".to_string()); }
    if result1.edx & (1 << 22) != 0 { features.push("fxsr".to_string()); }
    if result1.edx & (1 << 23) != 0 { features.push("sse".to_string()); }
    if result1.edx & (1 << 24) != 0 { features.push("sse2".to_string()); }
    if result1.edx & (1 << 25) != 0 { features.push("htt".to_string()); }
    
    // ECX features (leaf 1)
    if result1.ecx & (1 << 0) != 0 { features.push("sse3".to_string()); }
    if result1.ecx & (1 << 1) != 0 { features.push("pclmulqdq".to_string()); }
    if result1.ecx & (1 << 9) != 0 { features.push("ssse3".to_string()); }
    if result1.ecx & (1 << 12) != 0 { features.push("fma".to_string()); }
    if result1.ecx & (1 << 13) != 0 { features.push("cx16".to_string()); }
    if result1.ecx & (1 << 19) != 0 { features.push("sse4_1".to_string()); }
    if result1.ecx & (1 << 20) != 0 { features.push("sse4_2".to_string()); }
    if result1.ecx & (1 << 22) != 0 { features.push("movbe".to_string()); }
    if result1.ecx & (1 << 23) != 0 { features.push("popcnt".to_string()); }
    if result1.ecx & (1 << 25) != 0 { features.push("aes".to_string()); }
    if result1.ecx & (1 << 28) != 0 { features.push("avx".to_string()); }
    if result1.ecx & (1 << 30) != 0 { features.push("rdrnd".to_string()); }
    
    // CPUID leaf 7, subleaf 0 - Extended features
    let result7 = unsafe { cpuid(7, 0) };
    
    if result7.ebx & (1 << 3) != 0 { features.push("bmi1".to_string()); }
    if result7.ebx & (1 << 5) != 0 { features.push("avx2".to_string()); }
    if result7.ebx & (1 << 8) != 0 { features.push("bmi2".to_string()); }
    if result7.ebx & (1 << 18) != 0 { features.push("erms".to_string()); }
    if result7.ebx & (1 << 19) != 0 { features.push("rdseed".to_string()); }
    if result7.ebx & (1 << 20) != 0 { features.push("adx".to_string()); }
    if result7.ebx & (1 << 29) != 0 { features.push("sha".to_string()); }
    
    if result7.ecx & (1 << 5) != 0 { features.push("avx_vnni".to_string()); }
    
    // CPUID leaf 7, subleaf 1 - Additional features
    let result71 = unsafe { cpuid(7, 1) };
    
    if result71.ecx & (1 << 4) != 0 { features.push("avx_vnni_int8".to_string()); }
    if result71.edx & (1 << 5) != 0 { features.push("avx512_bf16".to_string()); }
    
    // CPUID leaf 0x80000001 - Extended features
    let result8 = unsafe { cpuid(0x80000001, 0) };
    
    if result8.edx & (1 << 27) != 0 { features.push("x64".to_string()); }
    if result8.ecx & (1 << 6) != 0 { features.push("sse4a".to_string()); }
    if result8.ecx & (1 << 5) != 0 { features.push("fma4".to_string()); }
    if result8.ecx & (1 << 16) != 0 { features.push("xop".to_string()); }
    
    // Check for AVX-512
    if result7.ebx & (1 << 16) != 0 { features.push("avx512f".to_string()); }
    if result7.ebx & (1 << 17) != 0 { features.push("avx512dq".to_string()); }
    if result7.ebx & (1 << 21) != 0 { features.push("avx512ifma".to_string()); }
    if result7.ebx & (1 << 26) != 0 { features.push("avx512cd".to_string()); }
    if result7.ebx & (1 << 28) != 0 { features.push("avx512bw".to_string()); }
    if result7.ebx & (1 << 29) != 0 { features.push("avx512vl".to_string()); }
    if result7.ebx & (1 << 30) != 0 { features.push("avx512bw".to_string()); }
    if result7.ebx & (1 << 31) != 0 { features.push("avx512dq".to_string()); }
    if result7.ecx & (1 << 1) != 0 { features.push("avx512_vbmi".to_string()); }
    if result7.ecx & (1 << 6) != 0 { features.push("avx512_vbmi2".to_string()); }
    if result7.ecx & (1 << 11) != 0 { features.push("avx512_vnni".to_string()); }
    if result7.ecx & (1 << 12) != 0 { features.push("avx512_bf16".to_string()); }
    if result7.edx & (1 << 2) != 0 { features.push("avx512_4vnniw".to_string()); }
    if result7.edx & (1 << 3) != 0 { features.push("avx512_4fmaps".to_string()); }
    
    // Check for VT-x (VMX)
    if result1.ecx & (1 << 5) != 0 { features.push("vmx".to_string()); }
    
    // Check for SMEP
    if result7.ebx & (1 << 7) != 0 { features.push("smep".to_string()); }
    
    // Check for EPT (Extended Page Tables)
    if result7.ecx & (1 << 1) != 0 { features.push("ept".to_string()); }
    
    features
}

/// Get physical core count using GetLogicalProcessorInformationEx
fn get_physical_cores() -> u32 {
    // First call to get required buffer size
    let mut size: u32 = 0;
    unsafe { GetLogicalProcessorInformationEx(RELATION_PROCESSOR_CORE, std::ptr::null_mut(), &mut size) };
    
    if size == 0 {
        return 0;
    }
    
    // Allocate buffer and get processor info
    let buffer = vec![0u8; size as usize];
    let result = unsafe { GetLogicalProcessorInformationEx(RELATION_PROCESSOR_CORE, buffer.as_ptr() as *mut _, &mut size) };
    
    if result == 0 {
        return 0;
    }
    
    // Count physical cores from the buffer
    let mut offset: usize = 0;
    let mut count: u32 = 0;
    
    while offset < size as usize {
        let info_ptr = unsafe { buffer.as_ptr().add(offset) };
        let info = unsafe { &*(info_ptr as *const windows_sys::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX) };
        
        if info.Relationship == RELATION_PROCESSOR_CORE {
            count += 1;
        }
        
        offset += info.Size as usize;
    }
    
    count
}

/// Get cache sizes using GetLogicalProcessorInformationEx
fn get_cache_sizes() -> (u32, u32, u32) {
    // First call to get required buffer size
    let mut size: u32 = 0;
    unsafe { GetLogicalProcessorInformationEx(RELATION_CACHE, std::ptr::null_mut(), &mut size) };
    
    if size == 0 {
        return (0, 0, 0);
    }
    
    // Allocate buffer and get cache info
    let buffer = vec![0u8; size as usize];
    let result = unsafe { GetLogicalProcessorInformationEx(RELATION_CACHE, buffer.as_ptr() as *mut _, &mut size) };
    
    if result == 0 {
        return (0, 0, 0);
    }
    
    // Sum cache sizes by level
    let mut l1_kb: u64 = 0;
    let mut l2_kb: u64 = 0;
    let mut l3_kb: u64 = 0;
    let mut offset: usize = 0;
    
    while offset < size as usize {
        let info_ptr = unsafe { buffer.as_ptr().add(offset) };
        let info = unsafe { &*(info_ptr as *const windows_sys::Win32::System::SystemInformation::SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX) };
        
        if info.Relationship == RELATION_CACHE {
            // Access cache data via the anonymous union
            let cache_level = unsafe { info.Anonymous.Cache.Level };
            let cache_size = unsafe { info.Anonymous.Cache.CacheSize };
            
            match cache_level {
                1 => l1_kb += cache_size as u64 / 1024,
                2 => l2_kb += cache_size as u64 / 1024,
                3 => l3_kb += cache_size as u64 / 1024,
                _ => {}
            }
        }
        
        offset += info.Size as usize;
    }
    
    (l1_kb as u32, l2_kb as u32, l3_kb as u32)
}

/// Main probe function
pub fn probe() -> Result<Cpu, ProbeError> {
    let vendor_id = get_vendor_id();
    let model_name = get_model_name();
    let architecture = get_architecture();
    let logical_cores = get_logical_cores();
    let physical_cores = get_physical_cores();
    let max_frequency = get_max_frequency();
    let features = get_cpu_features();
    let (cache_l1_kb, cache_l2_kb, cache_l3_kb) = get_cache_sizes();
    
    Ok(Cpu {
        vendor_id,
        model_name,
        architecture,
        physical_cores,
        logical_cores,
        max_frequency_mhz: max_frequency,
        cache_l1_kb,
        cache_l2_kb,
        cache_l3_kb,
        features,
    })
}

/// Create fallback CPU info
pub fn fallback() -> Cpu {
    Cpu {
        vendor_id: "Unknown".to_string(),
        model_name: "Unknown".to_string(),
        architecture: "Unknown".to_string(),
        physical_cores: 0,
        logical_cores: 0,
        max_frequency_mhz: 0.0,
        cache_l1_kb: 0,
        cache_l2_kb: 0,
        cache_l3_kb: 0,
        features: Vec::new(),
    }
}