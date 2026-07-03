//! Windows Service wrapper for Grypht Bus
//! 
//! Implements a Windows Service that wraps the bus console functionality.
//! Supports --foreground flag for console debugging.

use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{CloseHandle, NO_ERROR, ERROR_CALL_NOT_IMPLEMENTED};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SERVICE_ACCEPT_STOP, SERVICE_ACCEPT_SHUTDOWN, SERVICE_CONTROL_INTERROGATE,
    SERVICE_CONTROL_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_RUNNING, SERVICE_START_PENDING,
    SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_STATUS, SERVICE_TABLE_ENTRYW,
};
use windows_sys::Win32::System::EventLog::{
    ReportEventW, RegisterEventSourceW, EVENTLOG_ERROR_TYPE, EVENTLOG_INFORMATION_TYPE,
};

/// Service name constant
const SERVICE_NAME: &str = "GryphtBus";

/// Global shutdown flag
static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);

/// Get the shutdown flag
pub fn is_shutdown_requested() -> bool {
    SHUTDOWN_FLAG.load(Ordering::SeqCst)
}

/// Signal shutdown to the service
pub fn request_shutdown() {
    SHUTDOWN_FLAG.store(true, Ordering::SeqCst);
}

/// Log to Windows Event Log
pub fn log_event(message: &str, is_error: bool) {
    unsafe {
        let source_name: Vec<u16> = "Grypht\0".encode_utf16().collect();
        let event_message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        
        let event_source = RegisterEventSourceW(std::ptr::null(), source_name.as_ptr());
        if event_source == 0 {
            return;
        }
        
        let event_type = if is_error {
            EVENTLOG_ERROR_TYPE
        } else {
            EVENTLOG_INFORMATION_TYPE
        };
        
        ReportEventW(
            event_source,
            event_type,
            0,
            if is_error { 0xC0000001 } else { 0x40000001 },
            std::ptr::null_mut(),
            1,
            0,
            [event_message.as_ptr()].as_ptr(),
            std::ptr::null_mut(),
        );
        
        CloseHandle(event_source);
    }
}

/// Service control handler
unsafe extern "system" fn service_control_handler(
    dw_control: u32,
    _dw_event_type: u32,
    _lp_event_data: *mut std::ffi::c_void,
    _lp_context: *mut std::ffi::c_void,
) -> u32 {
    match dw_control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            log_event("Service stop requested", false);
            request_shutdown();
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

/// Service main entry point
unsafe extern "system" fn service_main(_dw_argc: u32, _lp_argv: *mut *mut u16) {
    // Register the control handler
    let service_name: Vec<u16> = SERVICE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    let status_handle = RegisterServiceCtrlHandlerExW(
        service_name.as_ptr() as *mut u16,
        Some(service_control_handler),
        std::ptr::null_mut(),
    );
    
    if status_handle == 0 {
        log_event("Failed to register service control handler", true);
        return;
    }
    
    // Initialize service status
    let mut status = SERVICE_STATUS {
        dwServiceType: 0x10, // SERVICE_WIN32_OWN_PROCESS
        dwCurrentState: SERVICE_START_PENDING,
        dwControlsAccepted: SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
        dwWin32ExitCode: NO_ERROR,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 3000,
    };
    
    // Report start pending
    SetServiceStatus(status_handle, &mut status);
    log_event("GryphtBus service starting...", false);
    
    // Signal that startup is complete
    status.dwCurrentState = SERVICE_RUNNING;
    status.dwCheckPoint = 0;
    status.dwWaitHint = 0;
    SetServiceStatus(status_handle, &mut status);
    
    log_event("GryphtBus service started successfully", false);
    
    // The actual bus logic is run in the foreground mode
    // In service mode, we just keep the service alive until shutdown
    while !is_shutdown_requested() {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    
    // Report stop pending
    status.dwCurrentState = SERVICE_STOP_PENDING;
    status.dwCheckPoint = 1;
    status.dwWaitHint = 30000; // 30 seconds
    SetServiceStatus(status_handle, &mut status);
    
    log_event("GryphtBus service stopping...", false);
    
    // Report stopped
    status.dwCurrentState = SERVICE_STOPPED;
    status.dwCheckPoint = 0;
    status.dwWaitHint = 0;
    SetServiceStatus(status_handle, &mut status);
    
    log_event("GryphtBus service stopped", false);
}

/// Run as Windows Service
pub fn run_service(_config_path: String) -> Result<(), Box<dyn std::error::Error>> {
    let service_name: Vec<u16> = SERVICE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    
    let service_table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: service_name.as_ptr() as *mut u16,
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: std::ptr::null_mut(),
            lpServiceProc: None,
        },
    ];
    
    log_event("Starting GryphtBus service control dispatcher", false);
    
    unsafe {
        StartServiceCtrlDispatcherW(service_table.as_ptr());
    }
    
    Ok(())
}