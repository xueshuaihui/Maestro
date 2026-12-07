param([string]$Out = "procs.txt", [string]$Pattern = "maestro|msedgewebview2|msiexec")
$ErrorActionPreference = "Continue"
$dir = "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts"
$path = Join-Path $dir $Out
"UTCNOW=" + (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ") | Out-File -Encoding utf8 $path
$procs = Get-CimInstance Win32_Process | Where-Object { $_.Name -match $Pattern }
if ($null -eq $procs) { "  (none)" | Out-File -Append -Encoding utf8 $path }
foreach ($p in $procs) {
  $cl = $p.CommandLine
  if ($null -eq $cl) { $cl = "" }
  if ($cl.Length -gt 400) { $cl = $cl.Substring(0, 400) }
  ("PID=" + $p.ProcessId + " PPID=" + $p.ParentProcessId + " NAME=" + $p.Name + " CMD=" + $cl) | Out-File -Append -Encoding utf8 $path
}
"COUNT=" + @($procs).Count | Out-File -Append -Encoding utf8 $path
