# Drags files out of the Explorer into Lihua on Windows with a real mouse: onto an answer that is being written, and onto a
# letter that nobody has begun to answer.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Carry {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  static void Go(int x, int y) { SetCursorPos(x, y); mouse_event(1, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(20); }
  public static void Take(int x, int y, int toX, int toY) {
    Go(x, y); System.Threading.Thread.Sleep(400); mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(200);
    for (int i = 1; i <= 40; i++) Go(x + (toX - x) * i / 40, y + (toY - y) * i / 40);
    for (int i = 0; i < 10; i++) Go(toX + i % 3, toY);
  }
  public static void Let() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
}
'@
Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
$box = "$env:USERPROFILE\Desktop\pier"; New-Item -ItemType Directory -Force $box | Out-Null
'High tide 07:42, low tide 13:55.' | Out-File "$box\Tide table.txt" -Encoding utf8
$bmp = New-Object System.Drawing.Bitmap 640, 400; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.Clear([System.Drawing.Color]::Teal); $bmp.Save("$box\Pier.png"); $g.Dispose(); $bmp.Dispose()
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Press 'Try with Sample Emails'; Start-Sleep 5; Say 'at first'
explorer.exe $box; Start-Sleep 5
$folder = $A::RootElement.FindAll($Tree::Children, $All) | Where-Object { $_.Current.ClassName -eq 'CabinetWClass' } | Select-Object -First 1
Write-Host "the folder: $($folder.Current.Name)"
[Hand]::MoveWindow([IntPtr]$folder.Current.NativeWindowHandle, 1340, 0, 570, 700, $true) | Out-Null; Start-Sleep 2
function File($name) {
  $one = $folder.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.Name -like "$name*" -and $_.Current.ControlType.ProgrammaticName -match 'ListItem|DataItem' } | Select-Object -First 1
  if (!$one) { Write-Host "::warning::the folder has no '$name'" }
  $one
}
function Drop($name, $x, $y, $as) {
  $one = File $name; if (!$one) { return }
  $b = $one.Current.BoundingRectangle
  [Carry]::Take([int]($b.X + [Math]::Min(40, $b.Width / 2)), [int]($b.Y + $b.Height / 2), $x, $y); Start-Sleep 1; Shot "$as-over"
  [Carry]::Let(); Start-Sleep 3; Shot "$as-let"; Names "$as-let"
  Write-Host "$as`: $((Get-Content "$out\$as-let.txt" | Select-String 'Tide table|Pier' | ForEach-Object Line) -join ' // ')"
}
On (Row 'Auntie, Your mother'); Start-Sleep 2; Keys '^r'; Start-Sleep 2; Shot 'd1-answer'
Drop 'Tide table' 700 560 'd2-answer'
Drop 'Pier' 700 560 'd3-picture'
Keys '{ESC}'; Start-Sleep 1
On (Row 'Zhou Yang, The tabby'); Start-Sleep 2
Drop 'Tide table' 700 400 'd4-letter'
Drop 'Tide table' 850 800 'd5-strip'
App | Stop-Process
