//! Configuration loading from SP-01 capability_map.json

use serde::Deserialize;

/// Bus configuration loaded from capability_map.json
#[derive(Debug, Clone, Deserialize)]
pub struct BusConfig {
    pub node_identity: String,
    pub max_message_size: usize,
    pub max_connections: usize,
}

/// Load configuration from the SP-01 capability_map.json
pub fn load_config(path: &str) -> Result<BusConfig, Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(path)?;
    let json: serde_json::Value = serde_json::from_str(&content)?;
    
    let node_identity = json["metadata"]["probe_id"]
        .as_str()
        .unwrap_or("default")
        .to_string();
    
    let ram_total_gb = json["memory"]["total_bytes"]
        .as_u64()
        .unwrap_or(8_000_000_000) as usize;
    
    let cpu_core_count = json["cpu"]["core_count"]
        .as_u64()
        .unwrap_or(4) as usize;
    
    // Compute max_message_size from ram_total_gb (1MB per GB, min 8MB, max 256MB)
    let max_message_size = (ram_total_gb / 1_000_000_000).max(8).min(256) * 1024 * 1024;
    
    // Compute max_connections from cpu_core_count (cores * 4, min 8, max 64)
    let max_connections = (cpu_core_count * 4).max(8).min(64);
    
    Ok(BusConfig {
        node_identity,
        max_message_size,
        max_connections,
    })
}