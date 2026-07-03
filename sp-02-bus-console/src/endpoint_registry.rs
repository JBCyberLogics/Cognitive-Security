//! Endpoint Registry Module
//! 
//! In-memory registry for Grypht bus endpoints with pre-registered system endpoints.

use dashmap::DashMap;
use std::sync::atomic::{AtomicU32, Ordering};

/// A registered endpoint in the Grypht bus
#[derive(Debug, Clone, serde::Serialize)]
pub struct Endpoint {
    /// Unique endpoint identifier (1-13 pre-registered, 14+ dynamic)
    pub id: u32,
    /// Human-readable endpoint name
    pub name: String,
    /// ISO 8601 timestamp of registration
    pub registered_at: String,
}

/// Thread-safe endpoint registry
pub struct EndpointRegistry {
    /// Concurrent hashmap of endpoint ID to Endpoint
    endpoints: DashMap<u32, Endpoint>,
    /// Next available endpoint ID (starts at 14 for dynamic registrations)
    next_id: AtomicU32,
}

impl EndpointRegistry {
    /// Create a new registry with pre-registered Grypht endpoints (IDs 1-13)
    pub fn new() -> Self {
        let registry = Self {
            endpoints: DashMap::new(),
            next_id: AtomicU32::new(14),
        };
        
        // Pre-register the 13 Grypht system endpoints
        let pre_registered = [
            (1, "kernel_driver"),
            (2, "static_ai_engine"),
            (3, "esca_engine"),
            (4, "behavioral_engine"),
            (5, "uvm_manager"),
            (6, "orchestrator"),
            (7, "threat_hunter"),
            (8, "predictive_engine"),
            (9, "mutation_engine"),
            (10, "deception_mesh"),
            (11, "dashboard"),
            (12, "cli_controller"),
            (13, "installer_updater"),
        ];
        
        let now = chrono::Utc::now().to_rfc3339();
        for (id, name) in pre_registered {
            registry.endpoints.insert(id, Endpoint {
                id,
                name: name.to_string(),
                registered_at: now.clone(),
            });
        }
        
        registry
    }
    
    /// Register a new endpoint with the given name
    /// Returns the assigned endpoint ID
    pub fn register(&self, name: &str) -> Result<u32, String> {
        // Check if name already exists
        for entry in self.endpoints.iter() {
            if entry.name == name {
                return Err("Endpoint already registered".to_string());
            }
        }
        
        // Get and increment next ID atomically
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        
        // Insert the new endpoint
        let endpoint = Endpoint {
            id,
            name: name.to_string(),
            registered_at: chrono::Utc::now().to_rfc3339(),
        };
        
        self.endpoints.insert(id, endpoint);
        Ok(id)
    }
    
    /// Unregister an endpoint by ID
    /// Returns error if endpoint not found
    pub fn unregister(&self, id: u32) -> Result<(), String> {
        if self.endpoints.remove(&id).is_none() {
            return Err("Endpoint not found".to_string());
        }
        Ok(())
    }
    
    /// List all registered endpoints, sorted by ID
    pub fn list(&self) -> Vec<Endpoint> {
        let mut endpoints: Vec<Endpoint> = self.endpoints
            .iter()
            .map(|entry| entry.value().clone())
            .collect();
        endpoints.sort_by_key(|e| e.id);
        endpoints
    }
    
    /// Get the count of registered endpoints
    pub fn count(&self) -> usize {
        self.endpoints.len()
    }
    
    /// Get an endpoint by ID
    pub fn get(&self, id: u32) -> Option<Endpoint> {
        self.endpoints.get(&id).map(|e| e.value().clone())
    }
}

impl Default for EndpointRegistry {
    fn default() -> Self {
        Self::new()
    }
}