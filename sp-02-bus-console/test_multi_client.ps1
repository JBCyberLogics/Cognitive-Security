# Multi-client message routing test (Alice, Bob, Charlie)
$ErrorActionPreference = "Stop"

$configPath = "C:\ProgramData\Grypht\capability_map.json"
$json = Get-Content $configPath -Raw | ConvertFrom-Json
$nodeIdentity = $json.metadata.probe_id
$pipeName = "grypht_bus_$nodeIdentity"

# Use unique names with timestamp to avoid conflicts
$timestamp = Get-Date -Format "HHmmss"
$aliceName = "Alice_$timestamp"
$bobName = "Bob_$timestamp"
$charlieName = "Charlie_$timestamp"

Write-Host "=== Multi-Client Message Routing Test ===" -ForegroundColor Cyan
Write-Host "Pipe: $pipeName" -ForegroundColor Gray
Write-Host "Names: $aliceName, $bobName, $charlieName`n" -ForegroundColor Gray

# Helper function to send framed message and get response
function Send-Command {
    param($pipe, $command)
    $bytes = [System.Text.Encoding]::ASCII.GetBytes($command)
    $header = [BitConverter]::GetBytes([int]$bytes.Length)
    [Array]::Reverse($header)
    $pipe.Write($header, 0, 4)
    $pipe.Write($bytes, 0, $bytes.Length)
    $pipe.Flush()
    
    # Read 4-byte length header
    $respHeader = New-Object byte[] 4
    $pipe.Read($respHeader, 0, 4)
    [Array]::Reverse($respHeader)
    $len = [BitConverter]::ToInt32($respHeader, 0)
    
    if ($len -eq 0) {
        return ""
    }
    
    # Read response body
    $respBytes = New-Object byte[] $len
    $totalRead = 0
    while ($totalRead -lt $len) {
        $read = $pipe.Read($respBytes, $totalRead, $len - $totalRead)
        if ($read -eq 0) { break }
        $totalRead += $read
    }
    return [System.Text.Encoding]::ASCII.GetString($respBytes, 0, $totalRead)
}

# Helper function to connect
function Connect-Pipe {
    $pipe = New-Object System.IO.Pipes.NamedPipeClientStream(".", "$pipeName", [System.IO.Pipes.PipeDirection]::InOut)
    $pipe.Connect(5000)
    return $pipe
}

try {
    # Client A (Alice) connects and registers
    Write-Host "[1] $aliceName connects and registers..." -ForegroundColor Yellow
    $alice = Connect-Pipe
    $resp = Send-Command $alice "REGISTER $aliceName"
    Write-Host "    Response: '$resp'"
    if ($resp -match "OK (\d+)") { $aliceId = $matches[1] }
    if ($aliceId) { Write-Host "    ID: $aliceId" -ForegroundColor Green }
    else { Write-Host "    [FAIL] No ID received" -ForegroundColor Red }

    # Client B (Bob) connects and registers
    Write-Host "`n[2] $bobName connects and registers..." -ForegroundColor Yellow
    $bob = Connect-Pipe
    $resp = Send-Command $bob "REGISTER $bobName"
    Write-Host "    Response: '$resp'"
    if ($resp -match "OK (\d+)") { $bobId = $matches[1] }
    if ($bobId) { Write-Host "    ID: $bobId" -ForegroundColor Green }
    else { Write-Host "    [FAIL] No ID received" -ForegroundColor Red }

    # Client C (Charlie) connects and registers
    Write-Host "`n[3] $charlieName connects and registers..." -ForegroundColor Yellow
    $charlie = Connect-Pipe
    $resp = Send-Command $charlie "REGISTER $charlieName"
    Write-Host "    Response: '$resp'"
    if ($resp -match "OK (\d+)") { $charlieId = $matches[1] }
    if ($charlieId) { Write-Host "    ID: $charlieId" -ForegroundColor Green }
    else { Write-Host "    [FAIL] No ID received" -ForegroundColor Red }

    # Alice sends message to Bob
    Write-Host "`n[4] $aliceName sends 'hello bob' to Bob (ID: $bobId)..." -ForegroundColor Yellow
    $payload = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("hello bob"))
    $resp = Send-Command $alice "SEND $bobId $payload"
    Write-Host "    Response: '$resp'"
    if ($resp -match "OK (.+)") { 
        $msgId1 = $matches[1].Trim()
        Write-Host "    Message ID: $msgId1" -ForegroundColor Green
    }

    # Bob checks PENDING
    Write-Host "`n[5] Bob checks PENDING..." -ForegroundColor Yellow
    $resp = Send-Command $bob "PENDING"
    Write-Host "    Response: '$resp'"
    if ($resp.Trim() -eq "1") { Write-Host "    [PASS] Bob has 1 message" -ForegroundColor Green }

    # Bob receives message
    Write-Host "`n[6] Bob receives message..." -ForegroundColor Yellow
    $resp = Send-Command $bob "RECV"
    Write-Host "    Response: $resp"
    $msg = $resp | ConvertFrom-Json
    $decodedPayload = [System.Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($msg.payload))
    if ($msg.sender_id -eq $aliceId -and $decodedPayload -eq "hello bob") {
        Write-Host "    [PASS] Message from Alice with correct payload" -ForegroundColor Green
    } else {
        Write-Host "    [FAIL] Payload mismatch or wrong sender" -ForegroundColor Red
    }

    # Bob sends reply to Alice
    Write-Host "`n[7] Bob sends 'hi alice' to Alice (ID: $aliceId)..." -ForegroundColor Yellow
    $payload = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("hi alice"))
    $resp = Send-Command $bob "SEND $aliceId $payload"
    Write-Host "    Response: '$resp'"
    if ($resp -match "OK (.+)") { 
        $msgId2 = $matches[1].Trim()
        Write-Host "    Message ID: $msgId2" -ForegroundColor Green
    }

    # Alice receives reply
    Write-Host "`n[8] Alice receives reply..." -ForegroundColor Yellow
    $resp = Send-Command $alice "RECV"
    Write-Host "    Response: $resp"
    $msg = $resp | ConvertFrom-Json
    $decodedPayload = [System.Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($msg.payload))
    if ($msg.sender_id -eq $bobId -and $decodedPayload -eq "hi alice") {
        Write-Host "    [PASS] Message from Bob with correct payload" -ForegroundColor Green
    } else {
        Write-Host "    [FAIL] Payload mismatch or wrong sender" -ForegroundColor Red
    }

    # Charlie checks for messages (should be empty)
    Write-Host "`n[9] Charlie checks for messages..." -ForegroundColor Yellow
    $resp = Send-Command $charlie "RECV"
    Write-Host "    Response: '$resp'"
    if ($resp.Trim() -eq "No messages") { Write-Host "    [PASS] Charlie has no messages" -ForegroundColor Green }
    else { Write-Host "    [FAIL] Expected 'No messages'" -ForegroundColor Red }

    # Alice sends to non-existent endpoint
    Write-Host "`n[10] Alice sends to non-existent endpoint 99..." -ForegroundColor Yellow
    $payload = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("test"))
    $resp = Send-Command $alice "SEND 99 $payload"
    Write-Host "    Response: '$resp'"
    if ($resp -match "ERROR Endpoint 99 not found") { Write-Host "    [PASS] Error returned for invalid endpoint" -ForegroundColor Green }
    else { Write-Host "    [FAIL] Expected error message" -ForegroundColor Red }

    # Alice sends multiple messages to Bob
    Write-Host "`n[11] Alice sends multiple messages to Bob..." -ForegroundColor Yellow
    $payload1 = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("msg1"))
    $payload2 = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("msg2"))
    $payload3 = [Convert]::ToBase64String([System.Text.Encoding]::ASCII.GetBytes("msg3"))
    $resp1 = Send-Command $alice "SEND $bobId $payload1"
    $resp2 = Send-Command $alice "SEND $bobId $payload2"
    $resp3 = Send-Command $alice "SEND $bobId $payload3"
    Write-Host "    Sent 3 messages"

    # Bob checks PENDING (should be 3)
    Write-Host "`n[12] Bob checks PENDING (should be 3)..." -ForegroundColor Yellow
    $resp = Send-Command $bob "PENDING"
    Write-Host "    Response: '$resp'"
    if ($resp.Trim() -eq "3") { Write-Host "    [PASS] Bob has 3 messages queued" -ForegroundColor Green }
    else { Write-Host "    [FAIL] Expected 3" -ForegroundColor Red }

    # Bob receives all 3 in order
    Write-Host "`n[13] Bob receives all 3 messages in order..." -ForegroundColor Yellow
    $msg1 = Send-Command $bob "RECV" | ConvertFrom-Json
    $msg2 = Send-Command $bob "RECV" | ConvertFrom-Json
    $msg3 = Send-Command $bob "RECV" | ConvertFrom-Json
    $p1 = [System.Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($msg1.payload))
    $p2 = [System.Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($msg2.payload))
    $p3 = [System.Text.Encoding]::ASCII.GetString([Convert]::FromBase64String($msg3.payload))
    Write-Host "    Received: $p1, $p2, $p3"
    if ($p1 -eq "msg1" -and $p2 -eq "msg2" -and $p3 -eq "msg3") {
        Write-Host "    [PASS] Messages received in FIFO order" -ForegroundColor Green
    } else {
        Write-Host "    [FAIL] Messages not in order" -ForegroundColor Red
    }

    # Cleanup
    Write-Host "`n[14] Cleanup - clients disconnect..." -ForegroundColor Yellow
    Send-Command $alice "QUIT" | Out-Null
    Send-Command $bob "QUIT" | Out-Null
    Send-Command $charlie "QUIT" | Out-Null
    $alice.Close()
    $bob.Close()
    $charlie.Close()
    Write-Host "    All clients disconnected" -ForegroundColor Green

    Write-Host "`n=== All Multi-Client Tests Completed ===" -ForegroundColor Cyan

} catch {
    Write-Host "Error: $_" -ForegroundColor Red
    Write-Host $_.ScriptStackTrace -ForegroundColor Red
}