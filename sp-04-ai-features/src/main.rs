use memmap2::Mmap;
use ort::session::Session;
use ort::init;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::Path;
use std::sync::Once;

const TOTAL_FEATURES: usize = 512;

#[derive(Serialize, Deserialize)]
struct FeatureOutput {
    file_path: String,
    file_size: u64,
    file_type: String,
    features: Vec<f32>,
    feature_groups: FeatureGroups,
    #[serde(skip_serializing_if = "Option::is_none")]
    benign_score: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    malicious_score: Option<f32>,
}

#[derive(Serialize, Deserialize)]
struct FeatureGroups {
    header_features: Vec<f32>,
    entropy_features: Vec<f32>,
    string_features: Vec<f32>,
    structural_features: Vec<f32>,
    import_features: Vec<f32>,
    section_features: Vec<f32>,
}

#[derive(Deserialize)]
struct CapabilityMap {
    cpu: CpuInfo,
}

#[derive(Deserialize)]
struct CpuInfo {
    features: Vec<String>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: grypht_ai_features.exe <file_path> [--model <onnx_model_path>]");
        std::process::exit(1);
    }

    let file_path = &args[1];
    let model_path = if args.len() >= 4 && args[2] == "--model" {
        Some(args[3].clone())
    } else {
        None
    };

    // If --model flag is provided, load model with auto-detection and print metadata
    if let Some(model) = model_path {
        match load_model_smart(&model) {
            Ok(_) => {
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    }

    // Otherwise, run feature extraction (backward compatible)
    match extract_features(file_path) {
        Ok(output) => {
            println!("{}", serde_json::to_string_pretty(&output).unwrap());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}

fn select_onnx_dll() -> Result<String, String> {
    let capability_path = r"C:\ProgramData\Grypht\capability_map.json";
    let path = Path::new(capability_path);
    
    if !path.exists() {
        return Err(format!("capability_map.json not found at {}", capability_path));
    }

    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let cap_map: CapabilityMap = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    
    let features = &cap_map.cpu.features;
    
    // Check for AVX2 first (highest performance)
    if features.iter().any(|f| f == "avx2") {
        let dll_path = r"C:\ProgramData\Grypht\onnx\onnxruntime_avx2.dll";
        if Path::new(dll_path).exists() {
            println!("Auto-detected CPU features. Selected DLL: {}", dll_path);
            return Ok(dll_path.to_string());
        }
    }
    
    // Check for AVX (this machine: i7-3667U has AVX but not AVX2)
    if features.iter().any(|f| f == "avx") {
        let dll_path = r"C:\ProgramData\Grypht\onnx\onnxruntime_avx.dll";
        if Path::new(dll_path).exists() {
            println!("Auto-detected CPU features. Selected DLL: {}", dll_path);
            return Ok(dll_path.to_string());
        }
    }
    
    // Check for SSE4.1
    if features.iter().any(|f| f == "sse4_1") {
        let dll_path = r"C:\ProgramData\Grypht\onnx\onnxruntime_base.dll";
        if Path::new(dll_path).exists() {
            println!("Auto-detected CPU features. Selected DLL: {}", dll_path);
            return Ok(dll_path.to_string());
        }
    }
    
    // Fallback: simulated heuristic mode
    Err("No compatible ONNX Runtime DLL found for this CPU. Falling back to simulated mode.".to_string())
}

fn load_model_smart(model_path: &str) -> Result<(), String> {
    let model = Path::new(model_path);
    if !model.exists() {
        return Err(format!("Model file not found: {}", model_path));
    }

    // Step 1: Select the correct ONNX Runtime DLL based on CPU features
    let dll_path = select_onnx_dll()?;
    
    // Step 2: Copy selected DLL to target/release/onnxruntime.dll (where ort crate expects it)
    let target_dll = Path::new("target/release/onnxruntime.dll");
    if let Some(parent) = target_dll.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(&dll_path, target_dll).map_err(|e| format!("Failed to copy DLL: {}", e))?;
    
    // Step 3: Set ORT_DYLIB_PATH environment variable for dynamic loading
    std::env::set_var("ORT_DYLIB_PATH", "target/release/onnxruntime.dll");
    
    // Step 4: Initialize ONNX Runtime
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if !init().commit() {
            panic!("Failed to initialize ONNX Runtime");
        }
    });
    
    // Step 4: Load model using ort crate
    println!("Loading ONNX model...");
    let session = Session::builder()
        .map_err(|e| format!("Failed to create session builder: {:?}", e))?
        .commit_from_file(model_path)
        .map_err(|e| format!("Failed to load ONNX model: {:?}", e))?;
    
    println!("Model loaded successfully");
    
    // Step 4: Print input metadata
    let inputs = session.inputs();
    println!("\nModel Input(s):");
    for (i, input) in inputs.iter().enumerate() {
        let dtype = input.dtype();
        let shape_str = if let Some(shape) = dtype.tensor_shape() {
            format!("{:?}", &*shape)
        } else {
            "unknown".to_string()
        };
        let type_str = if let Some(tensor_type) = dtype.tensor_type() {
            format!("{:?}", tensor_type)
        } else {
            format!("{:?}", dtype)
        };
        println!("  [{}] Name: {}", i, input.name());
        println!("       Shape: {}", shape_str);
        println!("       Type: {}", type_str);
    }
    
    // Step 5: Print output metadata
    let outputs = session.outputs();
    println!("\nModel Output(s):");
    for (i, output) in outputs.iter().enumerate() {
        let dtype = output.dtype();
        let shape_str = if let Some(shape) = dtype.tensor_shape() {
            format!("{:?}", &*shape)
        } else {
            "unknown".to_string()
        };
        let type_str = if let Some(tensor_type) = dtype.tensor_type() {
            format!("{:?}", tensor_type)
        } else {
            format!("{:?}", dtype)
        };
        println!("  [{}] Name: {}", i, output.name());
        println!("       Shape: {}", shape_str);
        println!("       Type: {}", type_str);
    }
    
    Ok(())
}

fn extract_features(file_path: &str) -> Result<FeatureOutput, String> {
    let path = Path::new(file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }

    let file = File::open(path).map_err(|e| e.to_string())?;
    let file_size = file.metadata().map_err(|e| e.to_string())?.len();
    let mmap = unsafe { Mmap::map(&file) }.map_err(|e| e.to_string())?;
    let data = &mmap[..];

    let file_type = detect_file_type(data);
    
    let header_features = extract_header_features(data, &file_type);
    let entropy_features = extract_entropy_features(data);
    let string_features = extract_string_features(data);
    let structural_features = extract_structural_features(data, file_size);
    let import_features = extract_import_features(data, &file_type);
    let section_features = extract_section_features(data, &file_type);

    let mut features = Vec::with_capacity(TOTAL_FEATURES);
    features.extend(header_features.iter().take(64).cloned());
    features.extend(entropy_features.iter().take(128).cloned());
    features.extend(string_features.iter().take(64).cloned());
    features.extend(structural_features.iter().take(64).cloned());
    features.extend(import_features.iter().take(64).cloned());
    features.extend(section_features.iter().take(128).cloned());
    
    while features.len() < TOTAL_FEATURES {
        features.push(0.0);
    }
    features.truncate(TOTAL_FEATURES);

    Ok(FeatureOutput {
        file_path: file_path.to_string(),
        file_size,
        file_type,
        features,
        feature_groups: FeatureGroups {
            header_features: header_features.into_iter().take(64).collect(),
            entropy_features: entropy_features.into_iter().take(128).collect(),
            string_features: string_features.into_iter().take(64).collect(),
            structural_features: structural_features.into_iter().take(64).collect(),
            import_features: import_features.into_iter().take(64).collect(),
            section_features: section_features.into_iter().take(128).collect(),
        },
        benign_score: None,
        malicious_score: None,
    })
}

fn detect_file_type(data: &[u8]) -> String {
    if data.len() < 2 {
        return "unknown".to_string();
    }
    if data.starts_with(b"MZ") {
        "pe".to_string()
    } else if data.starts_with(b"\x7fELF") {
        "elf".to_string()
    } else if data.starts_with(b"%PDF") {
        "pdf".to_string()
    } else if data.len() >= 4 && data[0] == 0x50 && data[1] == 0x4B && (data[2] == 0x03 || data[2] == 0x05 || data[2] == 0x07) && (data[3] == 0x04 || data[3] == 0x06 || data[3] == 0x08) {
        "zip".to_string()
    } else {
        "binary".to_string()
    }
}

fn extract_header_features(data: &[u8], file_type: &str) -> Vec<f32> {
    let mut features = vec![0.0; 64];
    
    if file_type == "pe" && data.len() >= 64 {
        features[0] = normalize_u16(data[0] as u16, 0, 255);
        features[1] = normalize_u16(data[1] as u16, 0, 255);
        
        let pe_offset = u32::from_le_bytes([data[0x3C], data[0x3D], data[0x3E], data[0x3F]]) as usize;
        features[2] = normalize_usize(pe_offset, 0, data.len());
        
        if pe_offset + 4 <= data.len() && data[pe_offset..].starts_with(b"PE\x00\x00") {
            features[3] = 1.0;
        }
        
        if pe_offset + 24 <= data.len() {
            let machine = u16::from_le_bytes([data[pe_offset + 4], data[pe_offset + 5]]);
            features[4] = match machine {
                0x014c => 1.0,
                0x8664 => 2.0,
                0x01c0 => 3.0,
                0xaa64 => 4.0,
                _ => 0.0,
            };
            
            let num_sections = u16::from_le_bytes([data[pe_offset + 6], data[pe_offset + 7]]);
            features[5] = normalize_u16(num_sections, 0, 32);
            
            let charac = u16::from_le_bytes([data[pe_offset + 18], data[pe_offset + 19]]);
            features[6] = if charac & 0x0002 != 0 { 1.0 } else { 0.0 };
            features[7] = if charac & 0x2000 != 0 { 1.0 } else { 0.0 };
            features[8] = if charac & 0x0100 != 0 { 1.0 } else { 0.0 };
            
            let opt_size = u16::from_le_bytes([data[pe_offset + 20], data[pe_offset + 21]]);
            features[9] = normalize_u16(opt_size, 0, 1024) / 1024.0;
        }
    }
    
    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash = hasher.finalize();
    for (i, &byte) in hash.iter().take(32).enumerate() {
        if i < 32 {
            features[16 + i] = byte as f32 / 255.0;
        }
    }
    
    for (i, &byte) in data.iter().take(16).enumerate() {
        features[48 + i] = byte as f32 / 255.0;
    }
    
    features
}

fn extract_entropy_features(data: &[u8]) -> Vec<f32> {
    let mut features = vec![0.0; 128];
    let window_size = 256;
    
    if data.len() < window_size {
        return features;
    }
    
    let num_windows = data.len().saturating_sub(window_size);
    let step = if num_windows > 0 { num_windows / 128 } else { 1 };
    
    for i in 0..128 {
        let start = (i * step).min(data.len().saturating_sub(window_size));
        let window = &data[start..start + window_size];
        let entropy = calculate_shannon_entropy(window);
        features[i] = entropy / 8.0;
    }
    
    features
}

fn calculate_shannon_entropy(data: &[u8]) -> f32 {
    let mut freq = [0u32; 256];
    for &byte in data {
        freq[byte as usize] += 1;
    }
    
    let len = data.len() as f32;
    let mut entropy = 0.0;
    
    for &count in &freq {
        if count > 0 {
            let p = count as f32 / len;
            entropy -= p * p.log2();
        }
    }
    
    entropy
}

fn extract_string_features(data: &[u8]) -> Vec<f32> {
    let mut features = vec![0.0; 64];
    
    let strings = extract_printable_strings(data, 4);
    
    let mut url_count = 0;
    let mut ip_count = 0;
    let mut base64_count = 0;
    let mut suspicious_count = 0;
    
    let suspicious_keywords = ["password", "secret", "key", "token", "api", "admin", "root", "cmd", "exec", "shell"];
    
    for s in &strings {
        let lower = s.to_lowercase();
        if lower.contains("http://") || lower.contains("https://") || lower.contains("www.") {
            url_count += 1;
        }
        if lower.contains("192.168.") || lower.contains("10.0.") || lower.contains("172.16.") {
            ip_count += 1;
        }
        if is_base64(s) && s.len() > 16 {
            base64_count += 1;
        }
        for kw in &suspicious_keywords {
            if lower.contains(kw) {
                suspicious_count += 1;
                break;
            }
        }
    }
    
    features[0] = (url_count as f32).min(255.0) / 255.0;
    features[1] = (ip_count as f32).min(255.0) / 255.0;
    features[2] = (base64_count as f32).min(255.0) / 255.0;
    features[3] = (suspicious_count as f32).min(255.0) / 255.0;
    features[4] = (strings.len() as f32).min(65535.0) / 65535.0;
    
    let lengths: Vec<usize> = strings.iter().map(|s| s.len()).collect();
    if !lengths.is_empty() {
        let avg_len = lengths.iter().sum::<usize>() as f32 / lengths.len() as f32;
        let max_len = *lengths.iter().max().unwrap_or(&1) as f32;
        features[5] = avg_len.min(255.0) / 255.0;
        features[6] = max_len.min(1000.0) / 1000.0;
    }
    
    let mut printable = 0;
    let mut null = 0;
    let mut high = 0;
    for &byte in data.iter().take(4096) {
        if byte == 0 { null += 1; }
        else if byte >= 32 && byte < 127 { printable += 1; }
        else if byte >= 128 { high += 1; }
    }
    let sample_size = data.len().min(4096) as f32;
    features[7] = printable as f32 / sample_size;
    features[8] = null as f32 / sample_size;
    features[9] = high as f32 / sample_size;
    
    features
}

fn extract_printable_strings(data: &[u8], min_len: usize) -> Vec<String> {
    let mut strings = Vec::new();
    let mut current = String::new();
    
    for &byte in data {
        if byte >= 32 && byte < 127 {
            current.push(byte as char);
        } else {
            if current.len() >= min_len {
                strings.push(current.clone());
            }
            current.clear();
        }
    }
    
    if current.len() >= min_len {
        strings.push(current);
    }
    
    strings
}

fn is_base64(s: &str) -> bool {
    if s.len() < 4 { return false; }
    s.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
}

fn extract_structural_features(data: &[u8], file_size: u64) -> Vec<f32> {
    let mut features = vec![0.0; 64];
    
    features[0] = (file_size as f32).log2().min(31.0) / 31.0;
    features[1] = (file_size % 512 == 0) as u8 as f32;
    features[2] = (file_size % 4096 == 0) as u8 as f32;
    
    let mut zero_runs = 0;
    let mut ff_runs = 0;
    let mut in_zero = false;
    let mut in_ff = false;
    
    for &byte in data.iter().take(4096) {
        if byte == 0 {
            if !in_zero { zero_runs += 1; in_zero = true; }
            in_ff = false;
        } else if byte == 0xFF {
            if !in_ff { ff_runs += 1; in_ff = true; }
            in_zero = false;
        } else {
            in_zero = false;
            in_ff = false;
        }
    }
    
    features[3] = (zero_runs as f32).min(255.0) / 255.0;
    features[4] = (ff_runs as f32).min(255.0) / 255.0;
    
    let entropy = calculate_shannon_entropy(&data[..data.len().min(1024)]);
    features[5] = entropy / 8.0;
    
    if data.len() > 1024 {
        let entropy = calculate_shannon_entropy(&data[data.len() - 1024..]);
        features[6] = entropy / 8.0;
    }
    
    features[7] = if data.len() > 4096 { 1.0 } else { 0.0 };
    
    let last_1k = &data[data.len().saturating_sub(1024)..];
    let padding_ratio = last_1k.iter().filter(|&&b| b == 0 || b == 0xFF).count() as f32 / 1024.0;
    features[8] = padding_ratio;
    
    features
}

fn extract_import_features(data: &[u8], file_type: &str) -> Vec<f32> {
    let mut features = vec![0.0; 64];
    
    if file_type != "pe" || data.len() < 64 {
        return features;
    }
    
    let pe_offset = u32::from_le_bytes([data[0x3C], data[0x3D], data[0x3E], data[0x3F]]) as usize;
    if pe_offset + 24 > data.len() { return features; }
    
    let strings = extract_printable_strings(data, 3);
    let import_apis = ["kernel32", "user32", "ntdll", "advapi32", "ws2_32", "urlmon", "wininet", "shell32", "comdlg32", "gdi32"];
    let mut api_counts = [0u32; 10];
    
    for s in &strings {
        let lower = s.to_lowercase();
        for (i, api) in import_apis.iter().enumerate() {
            if lower.contains(api) {
                api_counts[i] += 1;
            }
        }
    }
    
    for (i, &count) in api_counts.iter().enumerate().take(10) {
        features[i] = (count as f32).min(255.0) / 255.0;
    }
    
    let suspicious_apis = ["VirtualAlloc", "CreateRemoteThread", "WinExec", "ShellExecute", "LoadLibrary", "GetProcAddress", "WriteProcessMemory", "CreateProcess"];
    let mut susp_count = 0;
    for s in &strings {
        let lower = s.to_lowercase();
        for api in &suspicious_apis {
            if lower.contains(&api.to_lowercase()) {
                susp_count += 1;
                break;
            }
        }
    }
    features[10] = (susp_count as f32).min(255.0) / 255.0;
    
    features
}

fn extract_section_features(data: &[u8], file_type: &str) -> Vec<f32> {
    let mut features = vec![0.0; 128];
    
    if file_type != "pe" || data.len() < 64 {
        return features;
    }
    
    let pe_offset = u32::from_le_bytes([data[0x3C], data[0x3D], data[0x3E], data[0x3F]]) as usize;
    if pe_offset + 24 > data.len() { return features; }
    
    let num_sections = u16::from_le_bytes([data[pe_offset + 6], data[pe_offset + 7]]) as usize;
    let opt_header_size = u16::from_le_bytes([data[pe_offset + 20], data[pe_offset + 21]]) as usize;
    let section_table_offset = pe_offset + 24 + opt_header_size;
    
    for i in 0..8.min(num_sections) {
        let sec_offset = section_table_offset + i * 40;
        if sec_offset + 40 > data.len() { break; }
        
        let name = &data[sec_offset..sec_offset + 8];
        let name_str = String::from_utf8_lossy(name).trim_end_matches('\0').to_string();
        
        let virt_size = u32::from_le_bytes([data[sec_offset + 8], data[sec_offset + 9], data[sec_offset + 10], data[sec_offset + 11]]);
        let raw_size = u32::from_le_bytes([data[sec_offset + 16], data[sec_offset + 17], data[sec_offset + 18], data[sec_offset + 19]]);
        let characteristics = u32::from_le_bytes([data[sec_offset + 36], data[sec_offset + 37], data[sec_offset + 38], data[sec_offset + 39]]);
        
        let base = i * 16;
        features[base] = virt_size as f32 / 1_000_000.0;
        features[base + 1] = raw_size as f32 / 1_000_000.0;
        features[base + 2] = if virt_size > 0 { raw_size as f32 / virt_size as f32 } else { 0.0 };
        
        features[base + 3] = if characteristics & 0x20000000 != 0 { 1.0 } else { 0.0 };
        features[base + 4] = if characteristics & 0x40000000 != 0 { 1.0 } else { 0.0 };
        features[base + 5] = if characteristics & 0x80000000 != 0 { 1.0 } else { 0.0 };
        
        let mut hasher = Sha256::new();
        hasher.update(name_str.as_bytes());
        let hash = hasher.finalize();
        features[base + 6] = hash[0] as f32 / 255.0;
        features[base + 7] = hash[1] as f32 / 255.0;
    }
    
    features
}

fn normalize_u16(val: u16, min: u16, max: u16) -> f32 {
    if max <= min { return 0.0; }
    ((val.saturating_sub(min)) as f32 / (max - min) as f32).min(1.0)
}

fn normalize_usize(val: usize, min: usize, max: usize) -> f32 {
    if max <= min { return 0.0; }
    ((val.saturating_sub(min)) as f32 / (max - min) as f32).min(1.0)
}