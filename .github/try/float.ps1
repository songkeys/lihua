# float.ps1 <folder with Lihua-setup.exe> [<folder with another interface>]: what an assistant is sending, on a real screen
# with a real mouse: over other apps, without taking the keyboard from them, and pressed at the first click.
param([string]$got, [string]$with)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Top {
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] public static extern IntPtr PostMessage(IntPtr window, uint message, IntPtr a, IntPtr b);
}
'@
function Front() { $id = 0; [Top]::GetWindowThreadProcessId([Hand]::GetForegroundWindow(), [ref]$id) | Out-Null; (Get-Process -Id $id).ProcessName }
function Notes() { Get-Process notepad -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1 }
function Words() {
  $w = $A::FromHandle((Notes).MainWindowHandle)
  $field = $w.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.ControlType.ProgrammaticName -in 'ControlType.Document', 'ControlType.Edit' } | Select-Object -First 1
  $p = $null; if (!$field -or !$field.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$p)) { return 'no field' }
  $all = $p.DocumentRange.GetText(-1); $at = $p.DocumentRange.Clone(); $at.MoveEndpointByRange('End', $p.GetSelection()[0], 'Start')
  "'$($all.Substring(0, [Math]::Min(40, $all.Length)) -replace '\s+', ' ')' caret $($at.GetText(-1).Length)"
}
function Tell($when) { Write-Host "$when`: in front $(Front), its text $(Words)"; Say "   $when" }
function Count() { Press 'Count Down, Email from an assistant'; Start-Sleep -Milliseconds 1500 }
function Quick($name) { $one = Wait $name 5; if ($one) { On $one } }
Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if ($with) { Copy-Item "$with\*" "$app\nsh" -Recurse -Force; Write-Host 'with another interface' }
$env:LIHUA_DEV = 'try'
Start-Process "$app\Lihua.exe"; Start-Sleep 8
Press 'Try with Sample Emails'; Start-Sleep 5
Press 'Settings'; Start-Sleep 3; Press 'Devtools'; Start-Sleep 2; Shot '0-devtools'

Write-Host '== over another app'
$notes = "$env:RUNNER_TEMP\notes.txt"; 1..60 | ForEach-Object { 'Words of the user.' } | Set-Content $notes
Start-Process notepad $notes; Start-Sleep 4
[Top]::ShowWindow((Notes).MainWindowHandle, 3) | Out-Null; [Top]::SetForegroundWindow((Notes).MainWindowHandle) | Out-Null; Start-Sleep 1
Tell 'before'
Count; Tell 'it counts'; Shot '1-counts'
Keys 'typed meanwhile '; Tell 'typed'

Write-Host '== a click beside it'
$stop = (Wait 'Stop, Saturday at the lake').Current.BoundingRectangle; $x = [int]($stop.X - 300); $y = [int]($stop.Y - 250)
[Hand]::Click($x, $y, 1); Start-Sleep 1; Tell "clicked $x,$y, inside of its window"

Write-Host '== the first click on Stop'
Quick 'Stop, Saturday at the lake'; Start-Sleep -Milliseconds 600; Tell 'stopped'; Shot '2-stopped'
Write-Host "says: $((Wait 'Not sent. It is in Drafts' 3).Current.Name)"

Write-Host '== unfolded, and sent at once'
Count; Quick 'Claude Code to'; Start-Sleep 1; Tell 'unfolded'; Shot '3-unfolded'; Names '3-unfolded'
Quick 'Send Now, Saturday at the lake'; Start-Sleep -Milliseconds 800; Tell 'sent'; Shot '4-sent'
Start-Sleep 6; Say 'gone'; Shot '5-gone'

Write-Host '== changed after it was stopped'
Count; Quick 'Stop, Saturday at the lake'; Start-Sleep -Milliseconds 1200; Quick 'Edit, Saturday at the lake'; Start-Sleep 3; Tell 'changed'; Shot '6-edit'
Keys 'Written at once. '; Shot '7-written'

Write-Host '== over an app in full screen'
Start-Process msedge '--no-first-run --no-default-browser-check about:blank'; Start-Sleep 8; Keys '{F11}'; Start-Sleep 2; Write-Host "in front: $(Front)"
Count; Write-Host "it counts, in front: $(Front)"; Shot '8-full'
Quick 'Stop, Saturday at the lake'; Start-Sleep -Milliseconds 600; Write-Host "stopped, in front: $(Front)"; Shot '9-full-stopped'
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2

Write-Host '== all other windows closed while it counts'
Count
foreach ($w in Windows) { if ($w.Current.Name -ne 'What AI assistants are sending') { [Top]::PostMessage([IntPtr]$w.Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1 } }
Say 'closed'; Shot '10-closed'
Quick 'Stop, Saturday at the lake'; Start-Sleep 12; Say 'its slip is gone'; Shot '11-tray'
Write-Host "it runs: $([bool](App))"
Get-ChildItem "$env:APPDATA", "$env:LOCALAPPDATA" -Recurse -Filter app.log -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Tail 20 }
exit 0
