//! Grypht Bus Console Message Router
//! 
//! Windows Named Pipe server with message routing between endpoints.
//! Configuration loaded from SP-01 capability_map.json.
//! Supports both console mode (--foreground) and Windows Service mode.

mod config;
mod endpoint_registry;
mod message_router;
mod crypto_engine;
mod service;

use std::sync::Arc;
use tokio::net::windows::named_pipe::{ServerOptions, NamedPipeServer};
use tracing::{info, error};
use tracing_subscriber::fmt::format::FmtSpan;
use config::{load_config, BusConfig};
use endpoint_registry::EndpointRegistry;
use message_router::MessageRouter;
use crypto_engine::CryptoEngine;
use service::{is_shutdown_requested, log_event};

/// Default config path
const DEFAULT_CONFIG_PATH: &str = "C:\\ProgramData\\Grypht\\capability_map.json";

/// Buffer size constant
const BUFFER_SIZE: u32 = 65536;

/// Client session state
struct ClientSession {
    endpoint_id: u32,
    name: String,
    crypto: Option<CryptoEngine>,
}

/// Create and configure the named pipe server with dynamic pipe name
fn create_pipe_server(pipe_name: &str) -> Result<NamedPipeServer, std::io::Error> {
    ServerOptions::new()
        .first_pipe_instance(false) // Allow multiple instances for multi-client
        .in_buffer_size(BUFFER_SIZE)
        .out_buffer_size(BUFFER_SIZE)
        .create(pipe_name)
}

/// Read exactly n bytes from the server
async fn read_exact(server: &mut NamedPipeServer, buf: &mut [u8]) -> Result<usize, std::io::Error> {
    let mut total_read = 0;
    while total_read < buf.len() {
        server.readable().await?;
        match server.try_read(&mut buf[total_read..]) {
            Ok(0) => return Ok(0),
            Ok(n) => total_read += n,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(total_read)
}

/// Write exactly n bytes to the server
async fn write_all(server: &mut NamedPipeServer, buf: &[u8]) -> Result<(), std::io::Error> {
    let mut total_written = 0;
    while total_written < buf.len() {
        server.writable().await?;
        match server.try_write(&buf[total_written..]) {
            Ok(0) => return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "write zero")),
            Ok(n) => total_written += n,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Send a framed response
async fn send_response(server: &mut NamedPipeServer, response: &str) -> Result<(), std::io::Error> {
    let response_bytes = response.as_bytes();
    let len = response_bytes.len();
    // Send 4-byte big-endian length header
    let header = (len as u32).to_be_bytes();
    write_all(server, &header).await?;
    if len > 0 {
        write_all(server, response_bytes).await?;
    }
    Ok(())
}

/// Process a command and return the response
/// Note: Only SEND payloads are encrypted. Commands like REGISTER, LIST, WHOAMI are plaintext.
fn process_command(
    message: &str,
    session: &mut ClientSession,
    registry: &Arc<EndpointRegistry>,
    router: &Arc<MessageRouter>,
) -> String {
    let message = message.trim();
    
    // REGISTER <name> - Register a new endpoint (plaintext)
    if message.starts_with("REGISTER ") {
        let name = message.trim_start_matches("REGISTER ").trim();
        if name.is_empty() {
            return "ERROR Usage: REGISTER <name>".to_string();
        }
        match registry.register(name) {
            Ok(id) => {
                session.endpoint_id = id;
                session.name = name.to_string();
                info!("Client registered as {} with ID {}", name, id);
                format!("OK {}", id)
            }
            Err(e) => format!("ERROR {}", e),
        }
    }
    // SEND <target_id> <base64_payload> - Send encrypted message to target endpoint
    else if message.starts_with("SEND ") {
        let parts: Vec<&str> = message.trim_start_matches("SEND ").splitn(3, ' ').collect();
        if parts.len() < 2 {
            return "ERROR Usage: SEND <target_id> <base64_payload>".to_string();
        }
        
        let target_id: u32 = match parts[0].parse() {
            Ok(id) => id,
            Err(_) => return "ERROR Invalid target ID".to_string(),
        };
        
        let base64_payload = parts[1];
        let payload = match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, base64_payload) {
            Ok(p) => p,
            Err(e) => return format!("ERROR Invalid base64: {}", e),
        };
        
        // Encrypt the plaintext payload if crypto engine is available
        let encrypted_payload = if let Some(ref crypto_engine) = session.crypto {
            match crypto_engine.encrypt(&payload) {
                Ok(encrypted) => {
                    info!("Payload encrypted ({} bytes -> {} bytes)", payload.len(), encrypted.len());
                    encrypted
                }
                Err(e) => {
                    error!("Payload encryption failed: {}", e);
                    return "ERROR Encryption failed".to_string();
                }
            }
        } else {
            payload
        };
        
        // Check if target exists
        if registry.get(target_id).is_none() {
            return format!("ERROR Endpoint {} not found", target_id);
        }
        
        match router.send(session.endpoint_id, &session.name, target_id, encrypted_payload) {
            Ok(message_id) => {
                info!("Message {} routed from {} to {}", message_id, session.endpoint_id, target_id);
                format!("OK {}", message_id)
            }
            Err(e) => format!("ERROR {}", e),
        }
    }
    // RECV - Receive next message for this endpoint
    else if message == "RECV" {
        match router.receive(session.endpoint_id) {
            Ok(msg) => {
                // Decrypt the stored payload before returning to client
                let decrypted_payload = if let Some(ref crypto_engine) = session.crypto {
                    match crypto_engine.decrypt(&msg.payload) {
                        Ok(decrypted) => {
                            info!("Payload decrypted for RECV ({} bytes -> {} bytes)", msg.payload.len(), decrypted.len());
                            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &decrypted)
                        }
                        Err(e) => {
                            error!("Payload decryption failed: {}", e);
                            return "ERROR Decryption failed".to_string();
                        }
                    }
                } else {
                    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &msg.payload)
                };
                
                let response = serde_json::json!({
                    "message_id": msg.message_id,
                    "sender_id": msg.sender_id,
                    "sender_name": msg.sender_name,
                    "payload": decrypted_payload,
                    "timestamp": msg.timestamp
                }).to_string();
                
                info!("Message {} delivered to {}", msg.message_id, session.endpoint_id);
                response
            }
            Err(e) => e,
        }
    }
    // PENDING - Check pending message count (plaintext)
    else if message == "PENDING" {
        let count = router.queue_count(session.endpoint_id);
        count.to_string()
    }
    // WHOAMI - Get current endpoint info (plaintext)
    else if message == "WHOAMI" {
        let info = serde_json::json!({
            "endpoint_id": session.endpoint_id,
            "name": session.name,
            "pending": router.queue_count(session.endpoint_id),
            "encrypted": session.crypto.is_some()
        });
        serde_json::to_string(&info).unwrap_or_else(|_| "ERROR".to_string())
    }
    // LIST - List all registered endpoints (plaintext)
    else if message == "LIST" {
        let endpoints = registry.list();
        serde_json::to_string(&endpoints).unwrap_or_else(|_| "ERROR Failed to serialize".to_string())
    }
    // COUNT - Get endpoint count (plaintext)
    else if message == "COUNT" {
        registry.count().to_string()
    }
    // UNREGISTER <id> - Unregister an endpoint (plaintext)
    else if message.starts_with("UNREGISTER ") {
        let id_str = message.trim_start_matches("UNREGISTER ").trim();
        match id_str.parse::<u32>() {
            Ok(id) => match registry.unregister(id) {
                Ok(_) => {
                    if session.endpoint_id == id {
                        session.endpoint_id = 0;
                        session.name = String::new();
                    }
                    "OK".to_string()
                }
                Err(e) => format!("ERROR {}", e),
            },
            Err(_) => "ERROR Invalid ID".to_string(),
        }
    }
    // ECHO <message> - Echo back the message (plaintext)
    else if message.starts_with("ECHO ") {
        let echo_msg = message.trim_start_matches("ECHO ").trim();
        info!("Echo: {}", echo_msg);
        echo_msg.to_string()
    }
    // QUIT - Close connection (plaintext)
    else if message == "QUIT" {
        info!("Client {} requested disconnect", session.endpoint_id);
        "OK Goodbye".to_string()
    }
    // Unknown command (plaintext)
    else {
        format!("ERROR Unknown command: {}", message)
    }
}

/// Client handler loop
async fn client_loop(
    mut server: NamedPipeServer,
    registry: Arc<EndpointRegistry>,
    router: Arc<MessageRouter>,
) -> Result<(), std::io::Error> {
    // Wait for client connection
    match server.connect().await {
        Ok(_) => {
            info!("Client connected");
        }
        Err(e) => {
            error!("Failed to connect: {}", e);
            return Err(e);
        }
    }
    
    // Initialize client session with crypto engine
    let crypto = match CryptoEngine::new() {
        Ok(engine) => {
            info!("Crypto engine initialized for session");
            Some(engine)
        }
        Err(e) => {
            error!("Failed to initialize crypto engine: {}", e);
            None
        }
    };
    
    let mut session = ClientSession {
        endpoint_id: 0,
        name: String::new(),
        crypto,
    };
    
    let mut header_buf = [0u8; 4];
    
    loop {
        // Check for shutdown signal
        if is_shutdown_requested() {
            info!("Shutdown requested, closing client connection");
            break;
        }
        
        // Read 4-byte header
        let n = read_exact(&mut server, &mut header_buf).await?;
        if n == 0 {
            info!("Client disconnected");
            break;
        }
        if n < 4 {
            info!("Client disconnected (incomplete header)");
            break;
        }
        
        // Decode payload length from big-endian header
        let payload_len = u32::from_be_bytes(header_buf) as usize;
        
        // Validate payload length (max 1MB)
        const MAX_MESSAGE_SIZE: usize = 1024 * 1024;
        if payload_len > MAX_MESSAGE_SIZE {
            error!("Payload too large: {} bytes", payload_len);
            break;
        }
        
        if payload_len == 0 {
            // Empty message - just echo
            let header = (0u32).to_be_bytes();
            write_all(&mut server, &header).await?;
            continue;
        }
        
        // Read payload
        let mut payload = vec![0u8; payload_len];
        let n = read_exact(&mut server, &mut payload).await?;
        if n == 0 {
            info!("Client disconnected (incomplete payload)");
            break;
        }
        
        // Convert payload to string for command parsing (commands are plaintext)
        let message = String::from_utf8_lossy(&payload);
        info!("Received: {}", message.trim());
        
        // Process command (only SEND payloads are encrypted)
        let response = process_command(&message, &mut session, &registry, &router);
        
        // Send response (plaintext)
        send_response(&mut server, &response).await?;
        info!("Sent: {}", response.trim());
        
        // Check for QUIT
        if message.trim() == "QUIT" {
            break;
        }
    }
    
    Ok(())
}

/// Print configuration to console
fn print_config(config: &BusConfig) {
    println!("Node ID: {}", config.node_identity);
    println!("Max message size: {} bytes", config.max_message_size);
    println!("Max connections: {}", config.max_connections);
}

/// Run the bus server (shared between foreground and service modes)
async fn run_bus(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration from SP-01 JSON
    let config = match load_config(config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config from {}: {}", config_path, e);
            return Err(e.into());
        }
    };
    
    // Print configuration
    print_config(&config);
    
    // Create endpoint registry with pre-registered endpoints
    let registry = Arc::new(EndpointRegistry::new());
    println!("Endpoints pre-registered: {}", registry.count());
    
    // Create message router
    let router = Arc::new(MessageRouter::new());
    info!("Message router initialized");
    
    // Create pipe name with node identity
    let pipe_name = format!("\\\\.\\pipe\\grypht_bus_{}", config.node_identity);
    info!("Bus listening on {}", pipe_name);
    
    // Spawn task for each client connection
    let registry_clone = registry.clone();
    let router_clone = router.clone();
    let pipe_name_clone = pipe_name.clone();
    
    tokio::spawn(async move {
        loop {
            // Check for shutdown signal
            if is_shutdown_requested() {
                info!("Shutdown requested, stopping pipe server");
                break;
            }
            
            match create_pipe_server(&pipe_name_clone) {
                Ok(server) => {
                    let registry = registry_clone.clone();
                    let router = router_clone.clone();
                    
                    tokio::spawn(async move {
                        if let Err(e) = client_loop(server, registry, router).await {
                            error!("Client loop error: {}", e);
                        }
                    });
                }
                Err(e) => {
                    error!("Failed to create pipe: {}", e);
                    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                }
            }
            // Small delay between accepting connections
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }
    });
    
    // Wait for shutdown signal (Ctrl+C in foreground, service stop in service mode)
    info!("Press Ctrl+C to shutdown");
    tokio::signal::ctrl_c().await?;
    
    info!("Shutting down");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing subscriber
    tracing_subscriber::fmt()
        .with_span_events(FmtSpan::CLOSE)
        .with_target(false)
        .init();
    
    let args: Vec<String> = std::env::args().collect();
    
    // Check for --foreground flag
    let is_foreground = args.contains(&"--foreground".to_string());
    
    // Get config path from command line or use default
    // Skip --foreground flag when looking for config path
    let config_path = if is_foreground {
        args.iter()
            .skip(1)
            .find(|s| !s.starts_with("--"))
            .map(|s| s.as_str())
            .unwrap_or(DEFAULT_CONFIG_PATH)
    } else {
        args.get(1)
            .map(|s| s.as_str())
            .unwrap_or(DEFAULT_CONFIG_PATH)
    };
    
    if is_foreground {
        info!("Running in foreground mode");
        log_event("GryphtBus starting in foreground mode", false);
        run_bus(config_path).await?;
    } else {
        info!("Starting as Windows Service");
        service::run_service(config_path.to_string())?;
    }
    
    Ok(())
}