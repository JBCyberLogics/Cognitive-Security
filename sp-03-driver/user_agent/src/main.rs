//! Grypht User Agent - SP-03
//! 
//! Connects to SP-02 Bus and SP-03 Kernel Driver.
//! Registers as endpoint 1 "kernel_driver" and relays events.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeClient, ClientOptions};
use tokio::time::{interval, Duration};
use tracing::{info, error, Level};
use tracing_subscriber::fmt::format::FmtSpan;

mod config;

/// Default config path
const DEFAULT_CONFIG_PATH: &str = "C:\\ProgramData\\Grypht\\capability_map.json";

/// Buffer size for pipe communication
const BUFFER_SIZE: usize = 65536;

/// Global shutdown flag
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

/// Send a framed message to the bus
async fn send_framed(client: &mut NamedPipeClient, message: &str) -> Result<String, std::io::Error> {
    let bytes = message.as_bytes();
    let len = bytes.len() as u32;
    
    // Send 4-byte big-endian length header
    let header = len.to_be_bytes();
    client.write_all(&header).await?;
    if len > 0 {
        client.write_all(bytes).await?;
    }
    client.flush().await?;
    
    // Read response header
    let mut header_buf = [0u8; 4];
    client.read_exact(&mut header_buf).await?;
    let response_len = u32::from_be_bytes(header_buf) as usize;
    
    if response_len == 0 {
        return Ok(String::new());
    }
    
    // Read response payload
    let mut response_buf = vec![0u8; response_len];
    client.read_exact(&mut response_buf).await?;
    
    String::from_utf8(response_buf).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Connect to the bus and register as kernel_driver
async fn connect_to_bus(pipe_name: &str) -> Result<NamedPipeClient, std::io::Error> {
    info!("Connecting to bus at {}", pipe_name);
    
    let client = ClientOptions::new()
        .open(pipe_name)?;
    
    info!("Connected to bus");
    Ok(client)
}

/// Register on the bus and return our endpoint ID
/// Note: kernel_driver is pre-registered at ID 1, so registration may fail
async fn register_on_bus(client: &mut NamedPipeClient) -> Result<u32, std::io::Error> {
    info!("Registering as 'kernel_driver'");
    
    let response = send_framed(client, "REGISTER kernel_driver").await?;
    
    if response.starts_with("OK ") {
        let id: u32 = response.trim_start_matches("OK ").parse().unwrap_or(0);
        info!("Registered as endpoint {}", id);
        Ok(id)
    } else if response.contains("already registered") {
        // kernel_driver is pre-registered at ID 1
        info!("kernel_driver already registered, using endpoint 1");
        Ok(1)
    } else {
        error!("Registration failed: {}", response);
        Err(std::io::Error::new(std::io::ErrorKind::Other, response))
    }
}

/// Send heartbeat to the bus
async fn send_heartbeat(client: &mut NamedPipeClient, endpoint_id: u32) -> Result<(), std::io::Error> {
    let heartbeat = serde_json::json!({
        "type": "heartbeat",
        "endpoint_id": endpoint_id,
        "name": "kernel_driver",
        "status": "Active",
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }).to_string();
    
    // Send heartbeat as a message to ourselves (for logging purposes)
    let _response = send_framed(client, &format!("SEND {} {}", endpoint_id, base64::Engine::encode(&base64::engine::general_purpose::STANDARD, heartbeat.as_bytes()))).await;
    Ok(())
}

/// List endpoints on the bus
async fn list_endpoints(client: &mut NamedPipeClient) -> Result<String, std::io::Error> {
    send_framed(client, "LIST").await
}

/// Main bus connection loop
async fn bus_loop(pipe_name: String) {
    let mut retry_count = 0;
    const MAX_RETRIES: u32 = 10;
    
    loop {
        if SHUTDOWN.load(Ordering::Relaxed) {
            info!("Shutdown requested, exiting bus loop");
            break;
        }
        
        match connect_to_bus(&pipe_name).await {
            Ok(mut client) => {
                retry_count = 0;
                
                match register_on_bus(&mut client).await {
                    Ok(endpoint_id) => {
                        info!("Successfully registered as endpoint {}", endpoint_id);
                        
                        // Send initial heartbeat
                        if let Err(e) = send_heartbeat(&mut client, endpoint_id).await {
                            error!("Failed to send initial heartbeat: {}", e);
                        }
                        
                        // Heartbeat loop
                        let mut heartbeat_interval = interval(Duration::from_secs(5));
                        
                        loop {
                            if SHUTDOWN.load(Ordering::Relaxed) {
                                break;
                            }
                            
                            heartbeat_interval.tick().await;
                            
                            if let Err(e) = send_heartbeat(&mut client, endpoint_id).await {
                                error!("Heartbeat failed: {}", e);
                                break;
                            }
                            
                            info!("Heartbeat sent for endpoint {}", endpoint_id);
                        }
                    }
                    Err(e) => {
                        error!("Failed to register on bus: {}", e);
                    }
                }
            }
            Err(e) => {
                retry_count += 1;
                error!("Failed to connect to bus (attempt {}): {}", retry_count, e);
                
                if retry_count >= MAX_RETRIES {
                    error!("Max retries reached, exiting");
                    break;
                }
                
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
        
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Setup signal handlers for graceful shutdown
fn setup_shutdown_handler() {
    #[cfg(windows)]
    {
        tokio::spawn(async {
            tokio::signal::ctrl_c().await.ok();
            info!("Ctrl+C received, initiating shutdown");
            SHUTDOWN.store(true, Ordering::Relaxed);
        });
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_span_events(FmtSpan::CLOSE)
        .with_target(false)
        .init();
    
    info!("Grypht User Agent starting...");
    
    // Setup shutdown handler
    setup_shutdown_handler();
    
    // Load configuration to get node_id for pipe name
    let config_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_CONFIG_PATH.to_string());
    
    let node_id = match config::load_config(&config_path) {
        Ok(config) => config.node_identity,
        Err(e) => {
            info!("Could not load config: {}, using default node_id", e);
            "default".to_string()
        }
    };
    
    let pipe_name = format!("\\\\.\\pipe\\grypht_bus_{}", node_id);
    info!("Using pipe name: {}", pipe_name);
    
    // Run the bus connection loop
    bus_loop(pipe_name).await;
    
    info!("Grypht User Agent shutting down");
    Ok(())
}