param([string]$Out = "dom-snapshot.json", [string]$Port = "9222", [string]$JsFile = "")
$ErrorActionPreference = "Stop"
$list = Invoke-RestMethod -Uri ("http://127.0.0.1:" + $Port + "/json/list") -TimeoutSec 10
$page = $list | Where-Object { $_.type -eq "page" } | Select-Object -First 1
if ($null -eq $page) { Write-Output "no page target"; exit 1 }
Write-Output ("target=" + $page.id + " url=" + $page.url)

$ws = New-Object System.Net.WebSockets.ClientWebSocket
$ct = [System.Threading.CancellationToken]::None
$ws.ConnectAsync([Uri]$page.webSocketDebuggerUrl, $ct).Wait(10000) | Out-Null
Write-Output ("state=" + $ws.State)

$js = [string](Get-Content -Raw -Encoding UTF8 $JsFile)
$jsJson = ConvertTo-Json $js -Compress
$msg = '{"id":1,"method":"Runtime.evaluate","params":{"expression":' + $jsJson + ',"returnByValue":true}}'
Set-Content -Path ($Out + ".request.json") -Value $msg -Encoding UTF8
$bytes = [System.Text.Encoding]::UTF8.GetBytes($msg)
$seg = New-Object System.ArraySegment[byte] -ArgumentList @(, $bytes)
$ws.SendAsync($seg, [System.Net.WebSockets.WebSocketMessageType]::Text, $true, $ct).Wait(10000) | Out-Null
Write-Output "sent"

$buf = New-Object byte[] 4194304
$found = $null
for ($i = 0; $i -lt 30; $i++) {
  $sb = New-Object System.Text.StringBuilder
  do {
    $rs = New-Object System.ArraySegment[byte] -ArgumentList @(, $buf)
    $task = $ws.ReceiveAsync($rs, $ct)
    [void]$task.Wait(15000)
    $chunk = [System.Text.Encoding]::UTF8.GetString($buf, 0, $task.Result.Count)
    [void]$sb.Append($chunk)
  } while (-not $task.Result.EndOfMessage)
  $raw = $sb.ToString()
  if ($i -eq 0) { Write-Output ("first_msg_head=" + $raw.Substring(0, [Math]::Min(300, $raw.Length))) }
  $obj = $raw | ConvertFrom-Json
  if ($obj.id -eq 1) { $found = $obj; break }
}
$ws.Dispose()
if ($null -eq $found) { Write-Output "no matching response"; exit 3 }
if ($null -ne $found.result.exceptionDetails) {
  Write-Output ("JS_EXCEPTION: " + ($found.result.exceptionDetails | ConvertTo-Json -Depth 6 -Compress))
  exit 2
}
$value = $found.result.result.value
$jsonText = $value | ConvertTo-Json -Depth 10
Set-Content -Path $Out -Value $jsonText -Encoding UTF8
Write-Output ("wrote=" + $Out + " bytes=" + $jsonText.Length)
Write-Output ($value | ConvertTo-Json -Depth 10 -Compress)
