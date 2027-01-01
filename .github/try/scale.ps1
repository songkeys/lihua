# Lihua on a screen that is drawn larger, as nearly every laptop with Windows has it: 1920x1080 at 150 % has room for
# 1280x672 points, at 125 % for 1536x816. The step is set the way the settings of the system do it, and counts at once.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Scale {
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(long point, uint how);
  [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int kind, out uint x, out uint y);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint action, int size, IntPtr value, uint how);
  /// Real pixels for this script, whatever the scale is.
  public static string Real() { return SetProcessDpiAwarenessContext((IntPtr)(-4)) + " " + SetThreadDpiAwarenessContext((IntPtr)(-4)); }
  public static string To(int steps) { var done = SystemParametersInfo(0x9F, steps, IntPtr.Zero, 1); System.Threading.Thread.Sleep(3000); return done + ", " + Now(); }
  public static string Now() { SetThreadDpiAwarenessContext((IntPtr)(-4)); uint x, y; GetDpiForMonitor(MonitorFromPoint(0, 1), 0, out x, out y); return x * 100 / 96 + " %"; }
}
'@
Write-Host "real pixels: $([Scale]::Real())"
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
$with = "$PSScriptRoot\$($env:BUNDLE).nshc"; if (Test-Path $with) { Copy-Item $with "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
$kept = "$env:APPDATA\io.github.songkeys.lihua"
$first = $true
foreach ($steps in 2, 1) {
  App | Stop-Process; Start-Sleep 2
  Remove-Item "$kept\storage*" -Force -ErrorAction SilentlyContinue; Remove-Item "$env:APPDATA\Lihua\sample" -Recurse -Force -ErrorAction SilentlyContinue
  Write-Host "steps $steps`: $([Scale]::To($steps)); room $([System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea)"
  $s = "x$steps"
  explorer.exe $link; Start-Sleep 9; Shot "$s-1-greeting"; Say 'at first'
  Press 'Try with Sample Emails'; Start-Sleep 5; Shot "$s-2-inbox"
  $row = Row 'Mei Lin, Harbour Museum'; if ($row) { On $row; Start-Sleep 3; Shot "$s-3-letter" }
  Keys '^r'; Start-Sleep 2; Shot "$s-4-answer"; Keys '{ESC}'; Start-Sleep 1
  Keys '^f'; Keys 'nobody writes'; Start-Sleep 2; $row = Row 'The Sunday Margin'; if ($row) { On $row; Start-Sleep 5; Shot "$s-5-page"; $b = (Its 'Lihua').Current.BoundingRectangle; [Hand]::Wheel([int]($b.X + $b.Width * 0.65), [int]($b.Y + $b.Height * 0.5), -40); Start-Sleep 2; Shot "$s-6-page-end" }
  Keys '{ESC}'; Start-Sleep 1
  $row = Row 'Tom Whitfield'; if ($row) { On $row 2; Start-Sleep 4; Shot "$s-7-window"; Say 'a letter in its window'; Keys '{ESC}'; Start-Sleep 2 }
  Keys '^l'; Start-Sleep 2; Shot "$s-8-later"; Keys '{ESC}'; Start-Sleep 1
  $row = Row 'Tom Whitfield'; if ($row) { $b = $row.Current.BoundingRectangle; [Hand]::Right([int]($b.X + $b.Width / 2), [int]($b.Y + $b.Height / 2)); Start-Sleep 2; Shot "$s-9-menu"; Keys '{ESC}'; Start-Sleep 1 }
  Keys '^,'; Start-Sleep 4; Shot "$s-a-settings"; Say 'settings'; Keys '^w'; Start-Sleep 1
  Keys '^n'; Start-Sleep 2; Shot "$s-b-new"; Keys '{ESC}'; Start-Sleep 1
}
# And while it is open, as on a laptop that is put on a desk with another screen.
Write-Host "back while it is open: $([Scale]::To(0))"; Start-Sleep 2; Shot 'x0-back'; Say 'back at 100 %'
$row = Row 'Zhou Yang, The tabby'; if ($row) { On $row; Start-Sleep 3; Shot 'x0-letter' }
Write-Host "and to 150 % while it is open: $([Scale]::To(2))"; Start-Sleep 2; Shot 'x2-again'; Say 'again at 150 %'
App | Stop-Process
