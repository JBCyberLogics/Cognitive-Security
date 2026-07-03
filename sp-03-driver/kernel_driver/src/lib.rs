//! Grypht Core Kernel Driver - Rust Static Library
//! 
//! This is the Rust portion of the kernel driver that will be
//! linked with the C DDK shim to create grypht_core.sys.

#![no_std]

/// Panic handler for no_std environment
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// Initialize the driver - called from C shim
#[no_mangle]
pub extern "system" fn grypht_driver_init() -> i32 {
    0 // STATUS_SUCCESS
}

/// Cleanup the driver - called from C shim
#[no_mangle]
pub extern "system" fn grypht_driver_fini() -> i32 {
    0 // STATUS_SUCCESS
}

/// Get driver version
#[no_mangle]
pub extern "system" fn grypht_get_version() -> u32 {
    // Version 1.0.0: 0x00010000
    0x00010000
}