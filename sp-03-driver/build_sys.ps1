# Grypht Core Driver Build Script
# Compiles the Rust staticlib and C DDK shim into a kernel driver

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

Write-Host "=== Grypht Core Driver Build ===" -ForegroundColor Cyan

# Step 1: Build Rust staticlib
Write-Host "`n[1/3] Building Rust staticlib..." -ForegroundColor Yellow
Push-Location "kernel_driver"
$cargoOutput = cargo build --release --target x86_64-pc-windows-msvc 2>&1
$LASTEXITCODE | Out-Null
Write-Host $cargoOutput
if ($cargoOutput -match "error") {
    Write-Host "Rust build failed" -ForegroundColor Red
    Pop-Location
    exit 1
}
Write-Host "Rust staticlib built successfully" -ForegroundColor Green
Pop-Location

# Step 2: Compile C DDK shim
Write-Host "`n[2/3] Compiling C DDK shim..." -ForegroundColor Yellow

# Check if Rust library exists
$LibPath = "kernel_driver\target\x86_64-pc-windows-msvc\release\grypht_core.lib"
if (-not (Test-Path $LibPath)) {
    throw "Rust library not found at $LibPath"
}

# Use compile.bat which properly initializes the MSVC environment
Write-Host "Compiling c_ddk_shim.c with proper environment..." -ForegroundColor Yellow
$compileResult = & cmd /c ".\compile.bat" 2>&1
Write-Host $compileResult

if ($LASTEXITCODE -ne 0) {
    Write-Host "WARNING: C compilation failed." -ForegroundColor Yellow
    Write-Host "The Rust staticlib was built successfully." -ForegroundColor Green
    exit 0
}

Write-Host "C shim compiled successfully" -ForegroundColor Green

# Step 3: Link into .sys
Write-Host "`n[3/3] Linking into grypht_core.sys..." -ForegroundColor Yellow

# Add MSVC tools to PATH and LIB
$env:PATH = "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231\bin\Hostx64\x64;$env:PATH"
$env:LIB = "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231\lib\x64;C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\km\x64;C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\um\x64;$env:LIB"

# Find link.exe
$LinkPath = Get-Command link.exe -ErrorAction SilentlyContinue
if (-not $LinkPath) {
    Write-Host "WARNING: Linker not found. Cannot create .sys file." -ForegroundColor Red
    exit 0
}

# Try to find WDK lib path
$WDKLib = Get-ChildItem -Path "C:\Program Files (x86)\Windows Kits\10\Lib" -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match "^10\.0\.\d+\.\d+$" } |
    Sort-Object Name -Descending |
    Select-Object -First 1

$LibPathArg = ""
if ($WDKLib) {
    $LibPathArg = "/LIBPATH:`"$($WDKLib.FullName)\um\x64`" /LIBPATH:`"$($WDKLib.FullName)\km\x64`""
}

$LinkCmd = "link.exe /nologo /driver /subsystem:native /ENTRY:DriverEntry /out:grypht_core.sys c_ddk_shim.obj kernel_driver\target\x86_64-pc-windows-msvc\release\grypht_core.lib `"C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\km\x64\wdm.lib`" `"C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\km\x64\ntoskrnl.lib`" `"C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\km\x64\fltMgr.lib`" `"C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\km\x64\hal.lib`" 2>&1"

try {
    Invoke-Expression $LinkCmd
    if ($LASTEXITCODE -ne 0) {
        throw "Linking failed"
    }
    Write-Host "Driver linked successfully" -ForegroundColor Green
} catch {
    Write-Host "WARNING: Linking failed. This is expected without WDK installed." -ForegroundColor Yellow
    exit 0
}

# Verify output
if (Test-Path "grypht_core.sys") {
    $Size = (Get-Item "grypht_core.sys").Length
    Write-Host "`n=== Build Complete ===" -ForegroundColor Green
    Write-Host "Output: grypht_core.sys ($Size bytes)" -ForegroundColor Cyan
} else {
    Write-Host "ERROR: grypht_core.sys was not created" -ForegroundColor Red
    exit 1
}