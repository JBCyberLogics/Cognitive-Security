# Test Message Router functionality (using framed protocol)
$ErrorActionPreference = "Stop"

$configPath = "C:\ProgramData\Grypht\capability_map.json"

# Get node_identity from config
$json = Get-Content $configPath -Raw | ConvertFrom-Json
$nodeIdentity = $json.metadata.probe_id
$pipeName = "grypht_bus_$nodeIdentity"

# Generate unique client name
$clientName = "test_client_$([guid]::NewGuid().ToString().Substring(0,8))"

Write-Host "=== Testing Message Router (Framed Protocol) ===" -ForegroundColor Cyan
Write-Host "Pipe name: $pipeName" -ForegroundColor Gray
Write-Host "Client name: $clientName" -ForegroundColor Gray

# Wait for server to be ready
Start-Sleep -Milliseconds 500

try {
    # Connect to the server
    $pipe = New-Object System.IO.Pipes.NamedPipeClientStream(".", "$pipeName", [System.IO.Pipes.PipeDirection]::InOut)
    $pipe.Connect(5000)

    Write-Host "`n[1] Testing REGISTER command..." -ForegroundColor Yellow
    $msg = "REGISTER $clientName"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: $response"
    if ($response -match "^OK \d+$") {
        Write-Host "  [PASS] REGISTER successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] REGISTER failed" -ForegroundColor Red
    }

    Write-Host "`n[2] Testing LIST command..." -ForegroundColor Yellow
    $msg = "LIST"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: (JSON array with $($len) bytes)"
    if ($response -match "^\[") {
        Write-Host "  [PASS] LIST successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] LIST failed" -ForegroundColor Red
    }

    Write-Host "`n[3] Testing COUNT command..." -ForegroundColor Yellow
    $msg = "COUNT"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: $response"
    if ($response -match "^\d+$") {
        Write-Host "  [PASS] COUNT successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] COUNT failed" -ForegroundColor Red
    }

    Write-Host "`n[4] Testing WHOAMI command..." -ForegroundColor Yellow
    $msg = "WHOAMI"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: $response"
    if ($response -match "endpoint_id") {
        Write-Host "  [PASS] WHOAMI successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] WHOAMI failed" -ForegroundColor Red
    }

    Write-Host "`n[5] Testing PENDING command..." -ForegroundColor Yellow
    $msg = "PENDING"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: $response"
    if ($response -match "^\d+$") {
        Write-Host "  [PASS] PENDING successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] PENDING failed" -ForegroundColor Red
    }

    Write-Host "`n[6] Testing QUIT command..." -ForegroundColor Yellow
    $msg = "QUIT"
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($msg)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    $respBytes = New-Object byte[] $len
    $pipe.Read($respBytes, 0, $len)
    $response = [System.Text.Encoding]::ASCII.GetString($respBytes)
    Write-Host "Response: $response"
    if ($response -match "Goodbye") {
        Write-Host "  [PASS] QUIT successful" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] QUIT failed" -ForegroundColor Red
    }

    $pipe.Close()
    Write-Host "`n=== All tests completed ===" -ForegroundColor Cyan

} catch {
    Write-Host "Error: $_" -ForegroundColor Red
}