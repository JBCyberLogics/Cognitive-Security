# Test script for endpoint registry commands
$pipe = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'grypht_bus_019f14e1-103f-7760-9504-2a59726989d2')
$pipe.Connect(3000)

function Send-Command {
    param($msg)
    $message = [System.Text.Encoding]::UTF8.GetBytes($msg)
    $length = [System.BitConverter]::GetBytes([uint32]$message.Length)
    [Array]::Reverse($length)
    $pipe.Write($length, 0, 4)
    $pipe.Write($message, 0, $message.Length)
    $pipe.Flush()
    
    $header = New-Object byte[] 4
    $pipe.Read($header, 0, 4)
    [Array]::Reverse($header)
    $responseLen = [System.BitConverter]::ToUInt32($header, 0)
    $response = New-Object byte[] $responseLen
    $pipe.Read($response, 0, $responseLen)
    return [System.Text.Encoding]::UTF8.GetString($response)
}

Write-Host "=== Test 1: LIST (should show 13 endpoints) ==="
$result = Send-Command "LIST"
Write-Host $result
Write-Host ""

Write-Host "=== Test 2: COUNT (should be 13) ==="
$result = Send-Command "COUNT"
Write-Host $result
Write-Host ""

Write-Host "=== Test 3: REGISTER test_service (should be OK 14) ==="
$result = Send-Command "REGISTER test_service"
Write-Host $result
Write-Host ""

Write-Host "=== Test 4: LIST (should now show 14 endpoints) ==="
$result = Send-Command "LIST"
Write-Host $result
Write-Host ""

Write-Host "=== Test 5: REGISTER test_service again (should ERROR) ==="
$result = Send-Command "REGISTER test_service"
Write-Host $result
Write-Host ""

Write-Host "=== Test 6: UNREGISTER 14 (should be OK) ==="
$result = Send-Command "UNREGISTER 14"
Write-Host $result
Write-Host ""

Write-Host "=== Test 7: LIST (should be back to 13) ==="
$result = Send-Command "LIST"
Write-Host $result
Write-Host ""

Write-Host "=== Test 8: hello (should echo hello) ==="
$result = Send-Command "hello"
Write-Host $result
Write-Host ""

$pipe.Close()
Write-Host "=== All tests completed ==="