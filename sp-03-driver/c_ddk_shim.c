/*
 * Grypht Core Driver - C DDK Shim
 * 
 * This is the C portion that interfaces with the Windows Driver Kit (WDK).
 * It provides the DriverEntry and other DDK-required functions, then calls
 * into the Rust static library.
 */

#include <wdm.h>

/* External Rust functions */
extern int grypht_driver_init(void);
extern int grypht_driver_fini(void);
extern unsigned int grypht_get_version(void);

/* Driver object */
static PDRIVER_OBJECT g_DriverObject = NULL;

/*
 * Driver cleanup routine
 */
VOID
GryphtDriverUnload(
    _In_ PDRIVER_OBJECT DriverObject
)
{
    UNREFERENCED_PARAMETER(DriverObject);
    
    /* Call Rust cleanup */
    grypht_driver_fini();
    
    DbgPrint("Grypht Core Driver unloaded\n");
}

/*
 * Driver entry point
 */
NTSTATUS
DriverEntry(
    _In_ PDRIVER_OBJECT DriverObject,
    _In_ PUNICODE_STRING RegistryPath
)
{
    NTSTATUS status;
    unsigned int version;
    
    UNREFERENCED_PARAMETER(RegistryPath);
    
    g_DriverObject = DriverObject;
    
    /* Get version from Rust */
    version = grypht_get_version();
    DbgPrint("Grypht Core Driver loaded - Version: %d.%d.%d\n", 
             (version >> 16) & 0xFF,
             (version >> 8) & 0xFF,
             version & 0xFF);
    
    /* Set up driver object */
    DriverObject->DriverUnload = GryphtDriverUnload;
    
    /* Initialize Rust driver */
    status = (NTSTATUS)grypht_driver_init();
    if (!NT_SUCCESS(status)) {
        DbgPrint("Grypht Core Driver init failed: 0x%X\n", status);
        return status;
    }
    
    DbgPrint("Grypht Core Driver initialized successfully\n");
    
    return STATUS_SUCCESS;
}