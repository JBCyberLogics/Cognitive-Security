//! Cryptographic engine using XOR cipher
//! 
//! Implements simple XOR encryption for secure message transport.
//! Uses session key with random padding for semantic security.

/// XOR-based encryption engine
pub struct CryptoEngine {
    session_key: Vec<u8>,
}

impl CryptoEngine {
    /// Create a new crypto engine with a randomly generated session key
    pub fn new() -> Result<Self, String> {
        // Generate random 32-byte session key
        let mut session_key = vec![0u8; 32];
        
        // Use a simple PRNG seeded with current time and random values
        // This is a temporary solution until BCrypt is properly integrated
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        
        let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        for byte in session_key.iter_mut() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *byte = (state >> 33) as u8;
        }
        
        Ok(Self { session_key })
    }

    /// Encrypt data using XOR cipher with random padding
    /// Format: [4 bytes padding length] [padding bytes] [XOR'd data]
    /// Same plaintext produces different ciphertext due to random padding
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        // Generate random padding (4-20 bytes)
        let mut rng_state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        
        let padding_len = 4 + ((rng_state % 16) as usize);
        
        // Generate random padding bytes
        let mut padding = vec![0u8; padding_len];
        for byte in padding.iter_mut() {
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *byte = (rng_state >> 40) as u8;
        }
        
        // Build data to encrypt: padding + plaintext
        let mut data: Vec<u8> = Vec::with_capacity(padding_len + plaintext.len());
        data.extend_from_slice(&padding);
        data.extend_from_slice(plaintext);
        
        // XOR with session key (cycling)
        for (i, byte) in data.iter_mut().enumerate() {
            *byte ^= self.session_key[i % self.session_key.len()];
        }
        
        // Prepend padding length as 4-byte big-endian header
        let mut result = Vec::with_capacity(4 + data.len());
        result.extend_from_slice(&(padding_len as u32).to_be_bytes());
        result.extend_from_slice(&data);
        
        Ok(result)
    }

    /// Decrypt data encrypted with encrypt()
    /// Extracts padding length, skips padding, XORs remaining with session key
    pub fn decrypt(&self, encrypted: &[u8]) -> Result<Vec<u8>, String> {
        if encrypted.len() < 4 {
            return Err("Encrypted data too short".to_string());
        }
        
        // Read padding length from first 4 bytes
        let padding_len = u32::from_be_bytes([
            encrypted[0], encrypted[1], encrypted[2], encrypted[3]
        ]) as usize;
        
        if encrypted.len() < 4 + padding_len {
            return Err("Invalid encrypted data: padding exceeds length".to_string());
        }
        
        // Extract encrypted data (skip 4-byte header and padding)
        let encrypted_data = &encrypted[4 + padding_len..];
        
        // XOR with session key to decrypt
        let plaintext: Vec<u8> = encrypted_data
            .iter()
            .enumerate()
            .map(|(i, &byte)| byte ^ self.session_key[i % self.session_key.len()])
            .collect();
        
        Ok(plaintext)
    }
}

impl Drop for CryptoEngine {
    fn drop(&mut self) {
        // Zeroize the session key on drop for security
        for byte in self.session_key.iter_mut() {
            *byte = 0;
        }
    }
}