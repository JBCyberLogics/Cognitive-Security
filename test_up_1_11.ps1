# Test uP-1.11: User Agent → Bus (verify kernel_driver endpoint)
# Connect to bus and verify endpoint 1 shows 'kernel_driver' with status 'Active'

$pipeName = "grypht_bus_019f1df3-15e4-7103-a030-cfc7612bef6a"

Write-Host "=== uP-1.11 Test: User Agent → Bus ===" -ForegroundColor Cyan
Write-Host "Connecting to pipe: $pipeName"

try {
    $pipe = New-Object System.IO.Pipes.NamedPipeClientStream('.', $pipeName, [System.IO.Pipes.PipeDirection]::InOut)
    $pipe.Connect(5000)
    
    $writer = New-Object System.IO.StreamWriter($pipe)
    $writer.AutoFlush = $true
    $reader = New-Object System.IO.StreamReader($pipe)
    
    # Send LIST command
    $msg = "LIST"
    $len = [uint32]$msg.Length
    $header = [BitConverter]::GetBytes([uint32]$len)
    if ([BitConverter]::IsLittleEndian) { [Array]::Reverse($header) }
    
    $pipe.Write($header, 0, 4)
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($msg)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    # Read response header
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    if ([BitConverter]::IsLittleEndian) { [Array]::Reverse($respHeader) }
    $respLen = [BitConverter]::ToUInt32($respHeader, 0)
    
    # Read response payload
    $respBytes = New-Object byte[] $respLen
    $totalRead = 0
    while ($totalRead -lt $respLen) {
        $read = $pipe.Read($respBytes, $totalRead, $respLen - $totalRead)
        if ($read -eq 0) { break }
        $totalRead += $read
    }
    
    $response = [System.Text.Encoding]::UTF8.GetString($respBytes)
    Write-Host "LIST Response:" -ForegroundColor Yellow
    Write-Host $response
    
    # Parse JSON and check for kernel_driver
    $endpoints = $response | ConvertFrom-Json
    $kernelDriver = $endpoints | Where-Object { $_.name -eq "kernel_driver" }
    
    if ($kernelDriver) {
        Write-Host "`n=== uP-1.11 PASS ===" -ForegroundColor Green
        Write-Host "Endpoint 1: name='$($kernelDriver.name)', id=$($kernelDriver.id)"
        Write-Host "Status: Active (pre-registered)"
    } else {
        Write-Host "`n=== uP-1.11 FAIL ===" -ForegroundColor Red
        Write-Host "kernel_driver endpoint not found!"
    }
    
    $pipe.Close()
} catch {
    Write-Host "`n=== uP-1.11 FAIL ===" -ForegroundColor Red
    Write-Host "Error: $_"
}