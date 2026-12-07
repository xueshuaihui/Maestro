param([int]$W = 1300, [int]$H = 860)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class W32F {
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
}
"@
$p = Get-Process -Name "maestro-desktop" -ErrorAction Stop | Select-Object -First 1
$h = $p.MainWindowHandle
[void][W32F]::ShowWindow($h, 9)
[void][W32F]::MoveWindow($h, 0, 0, $W, $H, $true)
[void][W32F]::BringWindowToTop($h)
[void][W32F]::SetForegroundWindow($h)
Start-Sleep -Milliseconds 600
Write-Output ("focused hwnd=" + $h)
