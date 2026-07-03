//! Derived feature configuration
//! 
//! Computes derived features from raw probe data.

use serde::{Deserialize, Serialize};
use crate::cpu::Cpu;
use crate::gpu::Gpu;
use crate::storage::Storage;
use crate::tpm::Tpm;
use crate::power::Power;

/// Virtualization information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualizationInfo {
    /// Is running in a virtual machine
    pub is_guest: bool,
    /// Hypervisor name (if in VM)
    pub hypervisor: Option<String>,
}

/// Derived feature configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DerivedFeatureConfig {
    /// Virtualization information
    pub virtualization: VirtualizationInfo,
    /// Security level (High, Medium, Low)
    pub security_level: String,
    /// Is capable of HPC workloads
    pub hpc_capable: bool,
    /// Power profile (Mobile, Desktop)
    pub power_profile: String,
    /// Storage performance tier
    pub storage_performance_tier: String,
}

/// Check if running in a virtual machine using CPUID
fn detect_virtualization(cpu: &Cpu) -> VirtualizationInfo {
    // Check for hypervisor bit in CPUID leaf 1
    let is_guest = cpu.features.iter().any(|f| {
        // VMX (Intel) or SVM (AMD) indicates virtualization
        f == "vmx" || f == "ept"
    });
    
    // For now, we can't easily detect the hypervisor type without more CPUID work
    // This can be enhanced with leaf 0x40000000 detection
    let hypervisor = if is_guest {
        Some("Unknown".to_string())
    } else {
        None
    };
    
    VirtualizationInfo {
        is_guest,
        hypervisor,
    }
}

/// Compute security level based on TPM and CPU features
fn compute_security_level(tpm: &Tpm, cpu: &Cpu) -> String {
    let has_tpm2 = tpm.present && tpm.version.as_ref()
        .map(|v| v.starts_with("2."))
        .unwrap_or(false);
    
    let has_vmx = cpu.features.iter().any(|f| f == "vmx");
    let has_ept = cpu.features.iter().any(|f| f == "ept");
    let has_smep = cpu.features.iter().any(|f| f == "smep");
    
    if has_tpm2 && has_vmx && has_ept && has_smep {
        "High".to_string()
    } else if tpm.present || has_vmx {
        "Medium".to_string()
    } else {
        "Low".to_string()
    }
}

/// Check if system is HPC capable
fn compute_hpc_capable(gpu: &Gpu, cpu: &Cpu) -> bool {
    // Check for GPU with >= 4GB VRAM
    let has_powerful_gpu = gpu.devices.iter()
        .filter_map(|d| d.vram_size_bytes)
        .any(|vram| vram >= 4_000_000_000);
    
    // Check for AVX-512 support
    let has_avx512 = cpu.features.iter().any(|f| f.starts_with("avx512"));
    
    has_powerful_gpu && has_avx512
}

/// Compute power profile
fn compute_power_profile(power: &Power) -> String {
    if power.has_battery {
        "Mobile".to_string()
    } else {
        "Desktop".to_string()
    }
}

/// Compute storage performance tier
fn compute_storage_tier(storage: &Storage) -> String {
    let has_nvme = storage.disks.iter()
        .any(|d| d.model.to_uppercase().contains("NVME"));
    
    let has_ssd = storage.disks.iter().any(|d| !d.is_rotational);
    
    let all_hdd = !storage.disks.is_empty() && storage.disks.iter().all(|d| d.is_rotational);
    
    if has_nvme {
        "SSD_Performance".to_string()
    } else if has_ssd {
        "SSD_Standard".to_string()
    } else if all_hdd {
        "HDD".to_string()
    } else {
        "Unknown".to_string()
    }
}

/// Compute derived features from raw probe data
pub fn compute(
    cpu: &Cpu,
    gpu: &Gpu,
    storage: &Storage,
    tpm: &Tpm,
    power: &Power,
) -> DerivedFeatureConfig {
    DerivedFeatureConfig {
        virtualization: detect_virtualization(cpu),
        security_level: compute_security_level(tpm, cpu),
        hpc_capable: compute_hpc_capable(gpu, cpu),
        power_profile: compute_power_profile(power),
        storage_performance_tier: compute_storage_tier(storage),
    }
}