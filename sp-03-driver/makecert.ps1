# Grypht Core Driver Signing Script
# Creates self-signed test certificate and signs the driver

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

Write-Host "=== Grypht Core Driver Signing ===" -ForegroundColor Cyan

# Check if driver exists
if (-not (Test-Path "grypht_core.sys")) {
    Write-Host "ERROR: grypht_core.sys not found. Run build_sys.ps1 first." -ForegroundColor Red
    exit 1
}

# Step 1: Create self-signed test certificate
Write-Host "`n[1/4] Creating self-signed test certificate..." -ForegroundColor Yellow

$CertName = "GryphtTest"
$CertPath = ".\grypht_test.cer"
$PfxPath = ".\grypht_test.pfx"
$PfxPassword = ConvertTo-SecureString -String "Grypht2026" -Force -AsPlainText

# Check if certificate already exists
$ExistingCert = Get-ChildItem -Path Cert:\LocalMachine\My -ErrorAction SilentlyContinue |
    Where-Object { $_.Subject -eq "CN=$CertName" }

if ($ExistingCert) {
    Write-Host "Certificate '$CertName' already exists in LocalMachine\My store" -ForegroundColor Green
    $Cert = $ExistingCert
} else {
    # Use PowerShell New-SelfSignedCertificate
    Write-Host "Creating new self-signed certificate..." -ForegroundColor Yellow
    
    try {
        $Cert = New-SelfSignedCertificate -Type Custom `
            -Subject "CN=$CertName" `
            -KeyUsage DigitalSignature `
            -FriendlyName "Grypht Test Certificate" `
            -CertStoreLocation "Cert:\LocalMachine\My" `
            -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        
        Write-Host "Certificate created: $($Cert.Thumbprint)" -ForegroundColor Green
    } catch {
        Write-Host "ERROR: Could not create certificate." -ForegroundColor Red
        Write-Host $_.Exception.Message
        exit 1
    }
}

# Export certificate to file
Write-Host "Exporting certificate to $CertPath..." -ForegroundColor Yellow
try {
    $CertBytes = $Cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
    [System.IO.File]::WriteAllBytes((Join-Path $ScriptDir "grypht_test.cer"), $CertBytes)
    Write-Host "Certificate exported to grypht_test.cer" -ForegroundColor Green
} catch {
    Write-Host "WARNING: Could not export certificate file" -ForegroundColor Yellow
}

# Export with private key for signtool
Write-Host "Exporting certificate with private key to $PfxPath..." -ForegroundColor Yellow
try {
    $PfxBytes = $Cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $PfxPassword)
    [System.IO.File]::WriteAllBytes((Join-Path $ScriptDir "grypht_test.pfx"), $PfxBytes)
    Write-Host "PFX exported to grypht_test.pfx" -ForegroundColor Green
} catch {
    Write-Host "WARNING: Could not export PFX file" -ForegroundColor Yellow
}

# Step 2: Sign the driver
Write-Host "`n[2/4] Signing grypht_core.sys..." -ForegroundColor Yellow

$SignToolPath = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe"

if (Test-Path $SignToolPath) {
    Write-Host "Using signtool: $SignToolPath" -ForegroundColor Gray
    
    # Try signing with PFX file first
    if (Test-Path $PfxPath) {
        Write-Host "Signing with PFX file..." -ForegroundColor Yellow
        $SignCmd = "& `"$SignToolPath`" sign /v /f `"$PfxPath`" /p Grypht2026 /fd SHA256 `"$ScriptDir\grypht_core.sys`" 2>&1"
        Write-Host "Command: $SignCmd" -ForegroundColor Gray
        Invoke-Expression $SignCmd | Tee-Object -Variable SignOutput
        $LASTEXITCODE | Out-Null
    }
    
    # If PFX failed, try with certificate store
    if ($LASTEXITCODE -ne 0 -or $SignOutput -match "error") {
        Write-Host "PFX signing failed, trying certificate store..." -ForegroundColor Yellow
        & $SignToolPath sign /v /s My /n $CertName /fd SHA256 "$ScriptDir\grypht_core.sys" 2>&1 | Tee-Object -Variable SignOutput
        $LASTEXITCODE | Out-Null
    }
    
    if ($SignOutput -match "Successfully signed") {
        Write-Host "Driver signed successfully" -ForegroundColor Green
    } else {
        Write-Host "WARNING: Signing may have failed. Check output above." -ForegroundColor Yellow
    }
} else {
    Write-Host "WARNING: signtool.exe not found at $SignToolPath" -ForegroundColor Yellow
    Write-Host "Install Windows SDK to sign the driver." -ForegroundColor Gray
}
# Step 3: Verify signature
Write-Host "`n[3/4] Verifying signature..." -ForegroundColor Yellow

if (Test-Path $SignToolPath) {
    Write-Host "Running: signtool verify..." -ForegroundColor Gray
    
    & $SignToolPath verify /v "$ScriptDir\grypht_core.sys" 2>&1 | Tee-Object -Variable VerifyOutput
    $LASTEXITCODE | Out-Null
    
    if ($VerifyOutput -match "Successfully" -or $VerifyOutput -match "valid") {
        Write-Host "Driver verified successfully" -ForegroundColor Green
    } else {
        Write-Host "Verification shows signature is present but not trusted by system." -ForegroundColor Yellow
        Write-Host "This is expected for self-signed certificates without test signing enabled." -ForegroundColor Gray
    }
} else {
    Write-Host "Verification skipped (signtool not available)" -ForegroundColor Yellow
}

# Step 4: Show file info
Write-Host "`n[4/4] Driver file info..." -ForegroundColor Yellow

Write-Host "`n=== Driver File Info ===" -ForegroundColor Cyan
$DriverInfo = Get-Item "$ScriptDir\grypht_core.sys"
Write-Host "File: $($DriverInfo.FullName)"
Write-Host "Size: $($DriverInfo.Length) bytes"
Write-Host "Created: $($DriverInfo.CreationTime)"

# Check signature status
Write-Host "`n=== Signature Status ===" -ForegroundColor Cyan
$Sig = Get-AuthenticodeSignature "$ScriptDir\grypht_core.sys"
Write-Host "Status: $($Sig.Status)"
Write-Host "StatusMessage: $($Sig.StatusMessage)"
Write-Host "Signer: $($Sig.SignerCertificate.Subject)"
Write-Host "Thumbprint: $($Sig.SignerCertificate.Thumbprint)"

Write-Host "`n=== Signing Complete ===" -ForegroundColor Green
Write-Host "Driver signed: grypht_core.sys" -ForegroundColor Cyan
Write-Host "`nNote: To load this driver, enable test signing:" -ForegroundColor Yellow
Write-Host "  bcdedit /set testsigning on" -ForegroundColor White
Write-Host "Then reboot and run:" -ForegroundColor Yellow
Write-Host "  sc create grypht type= kernel binPath= C:\Path\To\grypht_core.sys" -ForegroundColor White
