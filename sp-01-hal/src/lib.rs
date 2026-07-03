//! Grypht Hardware Abstraction Layer
//! 
//! Live system capability probe that collects hardware information using
//! Windows APIs, CPUID, registry, and WMI.

pub mod metadata;
pub mod cpu;
pub mod memory;
pub mod gpu;
pub mod storage;
pub mod network;
pub mod tpm;
pub mod motherboard;
pub mod power;
pub mod operating_system;
pub mod derived;
pub mod log;

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Main capability map structure containing all probed system information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityMap {
    /// CPU core count (from logical cores)
    pub cpu_core_count: u32,
    /// Total RAM in GB
    pub ram_total_gb: f64,
    /// Probe metadata
    pub metadata: metadata::ProbeMetadata,
    /// CPU information
    pub cpu: cpu::Cpu,
    /// Memory information
    pub memory: memory::Memory,
    /// GPU information
    pub gpu: gpu::Gpu,
    /// Storage information
    pub storage: storage::Storage,
    /// Network information
    pub network: network::Network,
    /// TPM information
    pub tpm: tpm::Tpm,
    /// Motherboard information
    pub motherboard: motherboard::Motherboard,
    /// Power information
    pub power: power::Power,
    /// Operating system information
    pub operating_system: operating_system::OperatingSystem,
    /// Derived feature configuration
    pub derived_feature_configuration: derived::DerivedFeatureConfig,
    /// Probe execution log
    pub probe_log: log::ProbeLog,
}

/// Probe the entire system and return a capability map
pub fn probe_system() -> CapabilityMap {
    let start_time = Instant::now();
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    
    // Probe each subsystem, using fallback on error
    let metadata = match metadata::probe() {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!("Metadata probe failed: {}", e));
            metadata::fallback()
        }
    };
    
    let cpu = match cpu::probe() {
        Ok(c) => c,
        Err(e) => {
            errors.push(format!("CPU probe failed: {}", e));
            cpu::fallback()
        }
    };
    
    let memory = match memory::probe() {
        Ok(m) => m,
        Err(e) => {
            errors.push(format!("Memory probe failed: {}", e));
            memory::fallback()
        }
    };
    
    let gpu = match gpu::probe() {
        Ok(g) => g,
        Err(e) => {
            warnings.push(format!("GPU probe failed: {}", e));
            gpu::fallback()
        }
    };
    
    let storage = match storage::probe() {
        Ok(s) => s,
        Err(e) => {
            warnings.push(format!("Storage probe failed: {}", e));
            storage::fallback()
        }
    };
    
    let network = match network::probe() {
        Ok(n) => n,
        Err(e) => {
            warnings.push(format!("Network probe failed: {}", e));
            network::fallback()
        }
    };
    
    let tpm = match tpm::probe() {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!("TPM probe failed: {}", e));
            tpm::fallback()
        }
    };
    
    let motherboard = match motherboard::probe() {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!("Motherboard probe failed: {}", e));
            motherboard::fallback()
        }
    };
    
    let power = match power::probe() {
        Ok(p) => p,
        Err(e) => {
            warnings.push(format!("Power probe failed: {}", e));
            power::fallback()
        }
    };
    
    let operating_system = match operating_system::probe() {
        Ok(o) => o,
        Err(e) => {
            errors.push(format!("OS probe failed: {}", e));
            operating_system::fallback()
        }
    };
    
    // Compute derived features
    let derived_feature_configuration = derived::compute(&cpu, &gpu, &storage, &tpm, &power);
    
    // Calculate duration
    let duration_ms = start_time.elapsed().as_millis() as u64;
    
    // Build probe log
    let probe_log = log::ProbeLog {
        duration_ms,
        errors,
        warnings,
    };
    
    // Calculate summary fields
    let cpu_core_count = cpu.logical_cores;
    let ram_total_gb = memory.total_bytes as f64 / 1_073_741_824.0;
    
    CapabilityMap {
        cpu_core_count,
        ram_total_gb,
        metadata,
        cpu,
        memory,
        gpu,
        storage,
        network,
        tpm,
        motherboard,
        power,
        operating_system,
        derived_feature_configuration,
        probe_log,
    }
}