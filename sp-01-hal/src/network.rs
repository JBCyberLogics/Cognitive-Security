//! Network information probe
//! 
//! Collects network interface information using GetAdaptersAddresses.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_PREFIX, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Networking::WinSock::{
    inet_ntop, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, AF_INET, AF_INET6, AF_UNSPEC,
};

// Loopback type constant
const IF_TYPE_LOOPBACK: u32 = 24;

/// Network interface information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    /// Interface name
    pub name: String,
    /// MAC address
    pub mac_address: Option<String>,
    /// IPv4 addresses
    pub ipv4_addresses: Vec<String>,
    /// IPv6 addresses
    pub ipv6_addresses: Vec<String>,
    /// Is interface up
    pub is_up: bool,
    /// Speed in Mbps
    pub speed_mbps: Option<u64>,
    /// Is loopback
    pub is_loopback: bool,
}

/// Network information structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Network {
    /// List of network interfaces
    pub interfaces: Vec<NetworkInterface>,
}

/// Network probe error type
#[derive(Debug)]
pub struct ProbeError(pub String);

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Network probe error: {}", self.0)
    }
}

impl std::error::Error for ProbeError {}

/// Main probe function
pub fn probe() -> Result<Network, ProbeError> {
    let mut interfaces = Vec::new();
    
    // First call to get buffer size
    let mut buffer_size: u32 = 0;
    unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC as u32,
            GAA_FLAG_INCLUDE_PREFIX,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut buffer_size,
        );
    }
    
    if buffer_size == 0 {
        return Ok(Network { interfaces });
    }
    
    // Allocate buffer
    let mut buffer: Vec<u8> = vec![0; buffer_size as usize];
    let result: u32;
    
    unsafe {
        result = GetAdaptersAddresses(
            AF_UNSPEC as u32,
            GAA_FLAG_INCLUDE_PREFIX,
            std::ptr::null_mut(),
            buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
            &mut buffer_size,
        );
    }
    
    if result != ERROR_SUCCESS {
        return Ok(Network { interfaces });
    }
    
    // Parse adapter addresses
    let mut adapter_ptr = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    
    while !adapter_ptr.is_null() {
        let adapter = unsafe { &*adapter_ptr };
        
        // Get name
        let name = if adapter.FriendlyName.is_null() {
            if adapter.AdapterName.is_null() {
                String::from("Unknown")
            } else {
                unsafe { 
                    let len = (0..).take_while(|&i| *adapter.AdapterName.add(i) != 0).count();
                    OsString::from_wide(std::slice::from_raw_parts(adapter.AdapterName as *const u16, len))
                        .to_string_lossy()
                        .into_owned()
                }
            }
        } else {
            unsafe {
                let len = (0..).take_while(|&i| *adapter.FriendlyName.add(i) != 0).count();
                OsString::from_wide(std::slice::from_raw_parts(adapter.FriendlyName as *const u16, len))
                    .to_string_lossy()
                    .into_owned()
            }
        };
        
        // Get MAC address
        let mac_address = if adapter.PhysicalAddressLength > 0 {
            let mut mac = String::new();
            for i in 0..adapter.PhysicalAddressLength as usize {
                if i > 0 {
                    mac.push(':');
                }
                mac.push_str(&format!("{:02X}", adapter.PhysicalAddress[i]));
            }
            Some(mac)
        } else {
            None
        };
        
        // Get IP addresses
        let mut ipv4_addresses = Vec::new();
        let mut ipv6_addresses = Vec::new();
        
        let mut addr_ptr = adapter.FirstUnicastAddress;
        while !addr_ptr.is_null() {
            let addr = unsafe { &*addr_ptr };
            let sockaddr = addr.Address.lpSockaddr;
            
            if !sockaddr.is_null() {
                let sa = unsafe { &*(sockaddr as *const SOCKADDR) };
                
                if sa.sa_family as i32 == AF_INET as i32 {
                    let sin = unsafe { &*(sockaddr as *const SOCKADDR_IN) };
                    let mut buf: [u8; 16] = [0; 16];
                    unsafe {
                        inet_ntop(AF_INET as i32, &sin.sin_addr as *const _ as *const _, buf.as_mut_ptr() as *mut _, 16);
                    }
                    let ip = unsafe { std::str::from_utf8_unchecked(&buf) };
                    let ip = ip.trim_end_matches('\0');
                    if !ip.is_empty() {
                        ipv4_addresses.push(ip.to_string());
                    }
                } else if sa.sa_family as i32 == AF_INET6 as i32 {
                    let sin6 = unsafe { &*(sockaddr as *const SOCKADDR_IN6) };
                    let mut buf: [u8; 46] = [0; 46];
                    unsafe {
                        inet_ntop(AF_INET6 as i32, &sin6.sin6_addr as *const _ as *const _, buf.as_mut_ptr() as *mut _, 46);
                    }
                    let ip = unsafe { std::str::from_utf8_unchecked(&buf) };
                    let ip = ip.trim_end_matches('\0');
                    if !ip.is_empty() {
                        ipv6_addresses.push(ip.to_string());
                    }
                }
            }
            
            addr_ptr = addr.Next;
        }
        
        // Get status
        let is_up = adapter.OperStatus == 1; // IfOperStatusUp
        
        // Get speed
        let speed_mbps = if adapter.TransmitLinkSpeed > 0 {
            Some(adapter.TransmitLinkSpeed / 1_000_000)
        } else if adapter.ReceiveLinkSpeed > 0 {
            Some(adapter.ReceiveLinkSpeed / 1_000_000)
        } else {
            None
        };
        
        // Check if loopback
        let is_loopback = adapter.IfType == IF_TYPE_LOOPBACK;
        
        interfaces.push(NetworkInterface {
            name,
            mac_address,
            ipv4_addresses,
            ipv6_addresses,
            is_up,
            speed_mbps,
            is_loopback,
        });
        
        adapter_ptr = unsafe { (*adapter_ptr).Next };
    }
    
    Ok(Network { interfaces })
}

/// Create fallback network info
pub fn fallback() -> Network {
    Network {
        interfaces: Vec::new(),
    }
}