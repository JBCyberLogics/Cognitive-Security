//! Message Router for inter-endpoint message delivery
//! 
//! Routes messages between registered endpoints with in-memory queuing.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use dashmap::DashMap;

/// A message routed between endpoints
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutedMessage {
    /// Unique message ID (UUID v7)
    pub message_id: String,
    /// Endpoint ID of sender
    pub sender_id: u32,
    /// Endpoint name of sender
    pub sender_name: String,
    /// Raw message bytes
    pub payload: Vec<u8>,
    /// ISO 8601 timestamp
    pub timestamp: String,
}

impl RoutedMessage {
    /// Create a new routed message
    pub fn new(sender_id: u32, sender_name: String, payload: Vec<u8>) -> Self {
        Self {
            message_id: Uuid::now_v7().to_string(),
            sender_id,
            sender_name,
            payload,
            timestamp: chrono::Utc::now().to_rfc3339(),
        }
    }
}

/// Message router for inter-endpoint communication
pub struct MessageRouter {
    /// Message queues per endpoint ID
    queues: DashMap<u32, Vec<RoutedMessage>>,
}

impl MessageRouter {
    /// Create a new message router
    pub fn new() -> Self {
        Self {
            queues: DashMap::new(),
        }
    }

    /// Send a message to a target endpoint
    /// Returns the message ID on success
    pub fn send(
        &self,
        sender_id: u32,
        sender_name: &str,
        target_id: u32,
        payload: Vec<u8>,
    ) -> Result<String, String> {
        // Create the routed message
        let message = RoutedMessage::new(sender_id, sender_name.to_string(), payload);
        let message_id = message.message_id.clone();

        // Get or create queue for target
        let mut queue = self.queues.entry(target_id).or_insert_with(Vec::new);
        queue.push(message);

        Ok(message_id)
    }

    /// Receive a message for an endpoint (FIFO)
    /// Returns the message if one exists, error otherwise
    pub fn receive(&self, endpoint_id: u32) -> Result<RoutedMessage, String> {
        // Get mutable reference to the queue
        let mut queue = match self.queues.get_mut(&endpoint_id) {
            Some(q) => q,
            None => return Err("No messages".to_string()),
        };
        
        if queue.is_empty() {
            Err("No messages".to_string())
        } else {
            Ok(queue.remove(0))
        }
    }

    /// Peek at queue count without removing
    pub fn queue_count(&self, endpoint_id: u32) -> usize {
        self.queues
            .get(&endpoint_id)
            .map(|q| q.len())
            .unwrap_or(0)
    }

    /// Check if an endpoint has any queued messages
    #[allow(dead_code)]
    pub fn has_messages(&self, endpoint_id: u32) -> bool {
        self.queue_count(endpoint_id) > 0
    }

    /// Clear all queues (for testing)
    #[allow(dead_code)]
    pub fn clear(&self) {
        self.queues.clear();
    }
}

impl Default for MessageRouter {
    fn default() -> Self {
        Self::new()
    }
}