$pipe = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'grypht_bus_test')
$pipe.Connect(3000)

# Send first message
$message1 = [System.Text.Encoding]::UTF8.GetBytes('hello')
$length1 = [System.BitConverter]::GetBytes([uint32]$message1.Length)
[Array]::Reverse($length1)
$pipe.Write($length1, 0, 4)
$pipe.Write($message1, 0, $message1.Length)
$pipe.Flush()
$header = New-Object byte[] 4
$pipe.Read($header, 0, 4)
[Array]::Reverse($header)
$responseLen = [System.BitConverter]::ToUInt32($header, 0)
$response = New-Object byte[] $responseLen
$pipe.Read($response, 0, $responseLen)
Write-Host "Response 1:" ([System.Text.Encoding]::UTF8.GetString($response))

# Send second message
$message2 = [System.Text.Encoding]::UTF8.GetBytes('world')
$length2 = [System.BitConverter]::GetBytes([uint32]$message2.Length)
[Array]::Reverse($length2)
$pipe.Write($length2, 0, 4)
$pipe.Write($message2, 0, $message2.Length)
$pipe.Flush()
$header2 = New-Object byte[] 4
$pipe.Read($header2, 0, 4)
[Array]::Reverse($header2)
$responseLen2 = [System.BitConverter]::ToUInt32($header2, 0)
$response2 = New-Object byte[] $responseLen2
$pipe.Read($response2, 0, $responseLen2)
Write-Host "Response 2:" ([System.Text.Encoding]::UTF8.GetString($response2))

$pipe.Close()