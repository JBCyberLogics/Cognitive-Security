cd C:\Users\Lady-Justice\OneDrive\Desktop\Grypht1\sp-02-bus-console
$bus = Start-Process -FilePath '.\target\release\grypht_bus_console.exe' -ArgumentList '--foreground', 'C:\ProgramData\Grypht\capability_map.json' -PassThru -WindowStyle Minimized
Start-Sleep 4
$nodeId = '019f2992-9aad-7043-a625-fa8fcac597b0'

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
    $reg = Send-Msg $p 'REGISTER test'
    $list = Send-Msg $p 'LIST'
    $cnt = Send-Msg $p 'COUNT'
    $p.Close()
    Stop-Process -Id $bus.Id -Force
    Write-Host "reg=$reg"
    Write-Host "list=$list"
    Write-Host "cnt=$cnt"
    if ($reg -match 'OK' -and $list -match 'test' -and $cnt -eq '14') {
        Write-Host 'P1-T4 PASS' -ForegroundColor Green
    } else {
        Write-Host 'P1-T4 FAIL' -ForegroundColor Red
    }
} catch {
    Write-Host "P1-T4 FAIL: $_" -ForegroundColor Red
    Stop-Process -Id $bus.Id -Force -ErrorAction SilentlyContinue
}