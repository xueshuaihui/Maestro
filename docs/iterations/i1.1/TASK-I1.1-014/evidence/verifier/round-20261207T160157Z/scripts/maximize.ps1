param([switch]$Restore)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class W32M {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
$p = Get-Process -Name "maestro-desktop" -ErrorAction Stop | Select-Object -First 1
$h = $p.MainWindowHandle
[void][W32M]::ShowWindow($h, 9)
Start-Sleep -Milliseconds 300
if (-not $Restore) { [void][W32M]::ShowWindow($h, 3) }
[void][W32M]::SetForegroundWindow($h)
Start-Sleep -Milliseconds 700
$r = New-Object W32M+RECT
[void][W32M]::GetWindowRect($h, [ref]$r)
Write-Output ("rect=" + $r.Left + "," + $r.Top + "," + $r.Right + "," + $r.Bottom)
