cd C:\Users\Lady-Justice\OneDrive\Desktop\Grypht1\sp-02-bus-console
$bus = Start-Process -FilePath '.\target\release\grypht_bus_console.exe' -ArgumentList '--foreground', 'C:\ProgramData\Grypht\capability_map.json' -PassThru -WindowStyle Minimized
Start-Sleep 3

cd C:\Users\Lady-Justice\OneDrive\Desktop\Grypht1\sp-03-driver\user_agent
$agent = Start-Process -FilePath '.\target\release\grypht_user_agent.exe' -PassThru -WindowStyle Minimized
Start-Sleep 4

$config = Get-Content 'C:\ProgramData\Grypht\capability_map.json' | ConvertFrom-Json
$nodeId = $config.metadata.probe_id

function Send-Msg {
    param($p, $m)
    $b = [System.Text.Encoding]::UTF8.GetBytes($m)
    $l = [System.BitConverter]::GetBytes([uint32]$b.Length)
    [Array]::Reverse($l)
    $p.Write($l, 0, 4)
    $p.Write($b, 0, $b.Length)
    $p.Flush()
    $h = New-Object byte[] 4
    $p.Read($h, 0, 4) | Out-Null
    [Array]::Reverse($h)
    $rL = [System.BitConverter]::ToUInt32($h, 0)
    $r = New-Object byte[] $rL
    $p.Read($r, 0, $rL) | Out-Null
    [System.Text.Encoding]::UTF8.GetString($r)
}

try {
    $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', "grypht_bus_$nodeId")
    $p.Connect(5000)
    $list = Send-Msg $p 'LIST'
    $p.Close()
    if ($list -match 'kernel_driver') {
        Write-Host 'P1-T5 PASS' -ForegroundColor Green
    }
    else {
        Write-Host 'P1-T5 FAIL' -ForegroundColor Red
    }
}
catch {
    Write-Host "P1-T5 FAIL: $_" -ForegroundColor Red
}

Stop-Process -Id $bus.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $agent.Id -Force -ErrorAction SilentlyContinue