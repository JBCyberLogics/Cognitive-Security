//! Grypht HAL - CLI Entry Point
//! 
//! Command-line interface for the hardware abstraction layer probe.
//! Parses --output and --pretty flags, runs the system probe,
//! and outputs JSON capability map.

use grypht_hal::probe_system;
use std::env;
use std::fs;
use std::path::PathBuf;

const DEFAULT_OUTPUT_PATH: &str = "C:\\ProgramData\\Grypht\\capability_map.json";

fn main() {
    let args: Vec<String> = env::args().collect();
    
    let mut output_path: Option<PathBuf> = None;
    let mut pretty_print = false;
    
    // Parse command line arguments
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--output" => {
                if i + 1 < args.len() {
                    output_path = Some(PathBuf::from(&args[i + 1]));
                    i += 2;
                } else {
                    eprintln!("Error: --output requires a path argument");
                    std::process::exit(1);
                }
            }
            "--pretty" => {
                pretty_print = true;
                i += 1;
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "-v" | "--version" => {
                println!("grypht_hal v{}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            _ => {
                eprintln!("Error: Unknown argument: {}", args[i]);
                print_help();
                std::process::exit(1);
            }
        }
    }

    // Run the system probe
    println!("Probing system hardware...");
    let capability_map = probe_system();
    
    // Serialize to JSON
    let json_output = if pretty_print {
        serde_json::to_string_pretty(&capability_map)
            .expect("Failed to serialize capability map to JSON")
    } else {
        serde_json::to_string(&capability_map)
            .expect("Failed to serialize capability map to JSON")
    };

    // Output based on flags
    if let Some(path) = output_path {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)
                    .expect("Failed to create output directory");
            }
        }
        
        fs::write(&path, &json_output)
            .expect("Failed to write output file");
        
        println!("Capability map written to: {}", path.display());
    } else {
        // Print to stdout
        println!("{}", json_output);
    }

    // Print probe summary
    println!("\nProbe completed in {} ms", capability_map.probe_log.duration_ms);
    if !capability_map.probe_log.errors.is_empty() {
        println!("Errors: {}", capability_map.probe_log.errors.len());
        for err in &capability_map.probe_log.errors {
            println!("  - {}", err);
        }
    }
    if !capability_map.probe_log.warnings.is_empty() {
        println!("Warnings: {}", capability_map.probe_log.warnings.len());
        for warn in &capability_map.probe_log.warnings {
            println!("  - {}", warn);
        }
    }
}

fn print_help() {
    println!("grypht_hal - Grypht Hardware Abstraction Layer Probe");
    println!();
    println!("Usage: grypht_hal [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --output <PATH>    Path to write JSON file (default: {})", DEFAULT_OUTPUT_PATH);
    println!("  --pretty           Pretty-print JSON output");
    println!("  -h, --help         Show this help message");
    println!("  -v, --version      Show version information");
    println!();
    println!("Examples:");
    println!("  grypht_hal --pretty                          # Pretty print to stdout");
    println!("  grypht_hal --output /path/to/output.json     # Write to file");
    println!("  grypht_hal --output /path/to/output.json --pretty  # Write pretty-printed to file");
}