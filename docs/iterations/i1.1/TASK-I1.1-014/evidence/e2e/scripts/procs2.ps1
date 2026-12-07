param([string]$Out = "tree.txt")
$ErrorActionPreference = "Continue"
$dir = "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts"
$path = Join-Path $dir $Out
"UTCNOW=" + (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ") | Out-File -Encoding utf8 $path
$all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine, CreationDate
$map = @{}
foreach ($p in $all) { $map[[int]$p.ProcessId] = $p }
$apps = $all | Where-Object { $_.Name -eq "maestro-desktop.exe" }
if ($null -eq $apps) { "MAESTRO_NOT_RUNNING" | Out-File -Append -Encoding utf8 $path }
foreach ($a in $apps) {
    $par = $map[[int]$a.ParentProcessId]
    $parName = if ($null -ne $par) { $par.Name } else { "<gone>" }
    ("APP PID=" + $a.ProcessId + " PPID=" + $a.ParentProcessId + " PARENT=" + $parName + " CREATED=" + $a.CreationDate.ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ") + " EXE=" + $a.ExecutablePath) | Out-File -Append -Encoding utf8 $path
    ("  APP_CMDLINE=" + $a.CommandLine) | Out-File -Append -Encoding utf8 $path
    $kids = $all | Where-Object { $_.ParentProcessId -eq $a.ProcessId }
    foreach ($k in $kids) {
        ("  CHILD PID=" + $k.ProcessId + " " + $k.Name + " webview2_host=1") | Out-File -Append -Encoding utf8 $path
        $gkids = $all | Where-Object { $_.ParentProcessId -eq $k.ProcessId }
        foreach ($g in $gkids) {
            $type = ""
            if ($null -ne $g.CommandLine) {
                if ($g.CommandLine -match "--type=([a-z-]+)") { $type = $Matches[1] }
            }
            ("    GRANDCHILD PID=" + $g.ProcessId + " TYPE=" + $type + " NAME=" + $g.Name) | Out-File -Append -Encoding utf8 $path
        }
    }
}
"TOTAL_PROCESSES=" + @($all).Count | Out-File -Append -Encoding utf8 $path
