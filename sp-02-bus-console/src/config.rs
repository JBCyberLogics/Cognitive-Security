//! Configuration module for Grypht Bus Console
//! 
//! Reads capability_map.json from SP-01 probe and computes bus configuration.

/// Bus configuration loaded from SP-01 capability_map.json
#[derive(Debug, Clone)]
pub struct BusConfig {
    /// Node identity from metadata.probe_id
    pub node_identity: String,
    /// Maximum message size in bytes (computed from ram_total_gb)
    pub max_message_size: usize,
    /// Maximum concurrent connections (computed from cpu_core_count)
    pub max_connections: usize,
    /// Total RAM in GB from JSON (for logging/debugging)
    #[allow(dead_code)]
    pub ram_total_gb: f64,
    /// CPU core count from JSON (for logging/debugging)
    #[allow(dead_code)]
    pub cpu_core_count: u32,
}

/// Load configuration from SP-01 capability_map.json
pub fn load_config(path: &str) -> Result<BusConfig, Box<dyn std::error::Error>> {
    // Read file contents
    let contents = std::fs::read_to_string(path)?;
    
    // Parse JSON
    let json: serde_json::Value = serde_json::from_str(&contents)?;
    
    // Extract values from JSON
    let node_identity = json["metadata"]["probe_id"]
        .as_str()
        .ok_or("Missing metadata.probe_id")?
        .to_string();
    
    let ram_total_gb = json["ram_total_gb"]
        .as_f64()
        .ok_or("Missing ram_total_gb")?;
    
    let cpu_core_count = json["cpu_core_count"]
        .as_u64()
        .ok_or("Missing cpu_core_count")? as u32;
    
    // Compute max_message_size from ram_total_gb
    let max_message_size = if ram_total_gb >= 8.0 {
        1048576  // 1MB for systems with 8GB+ RAM
    } else if ram_total_gb >= 4.0 {
        524288   // 512KB for systems with 4GB+ RAM
    } else {
        65536    // 64KB for systems with less than 4GB RAM
    };
    
    // Compute max_connections from cpu_core_count
    let max_connections = std::cmp::min(std::cmp::max(cpu_core_count * 4, 8), 64) as usize;
    
    Ok(BusConfig {
        node_identity,
        max_message_size,
        max_connections,
        ram_total_gb,
        cpu_core_count,
    })
}