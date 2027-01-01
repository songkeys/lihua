# Starts the installed app again while it runs: behind another window, minimized, and with only its settings open.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Front {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
  public static uint Pid() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); return pid; }
}
'@
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
function Main() { Windows | Where-Object { $_.Current.Name -eq 'Lihua' } | Select-Object -First 1 }
function Tell($what) {
  $all = @(App); $front = Get-Process -Id ([Front]::Pid()) -ErrorAction SilentlyContinue
  $h = (Main).Current.NativeWindowHandle
  Write-Host "$what -> $($all.Count) running ($(($all | ForEach-Object Id) -join ', ')), in front: $($front.Name), its window: $(if (!$h) { 'none' } elseif ([Front]::IsIconic([IntPtr]$h)) { 'minimized' } else { 'shown' })"
}
# As the start menu does.
function Again() { explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"; Start-Sleep 6 }
foreach ($once in $false, $true) {
  Write-Host "== singleInstance: $once"
  if ($once) {
    $json = Get-Content "$app\nsh\app.json" -Raw | ConvertFrom-Json
    $json | Add-Member singleInstance $true
    [IO.File]::WriteAllText("$app\nsh\app.json", ($json | ConvertTo-Json -Compress))
  }
  Get-Content "$app\nsh\app.json"
  Again; Again; Tell 'started'
  Again; Tell 'started again'; Shot "once-$once"
  Start-Process notepad; Start-Sleep 3; Tell 'behind the notepad'
  Again; Tell 'started again'; Shot "once-$once-front"
  if ($once) {
    [Front]::ShowWindow([IntPtr](Main).Current.NativeWindowHandle, 6) | Out-Null; Start-Sleep 2; Tell 'minimized'
    Again; Tell 'started again'; Shot "once-$once-minimized"
    Press 'Try with Sample Emails'; Start-Sleep 4; Press 'Settings'; Start-Sleep 3
    (Main).GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close(); Start-Sleep 2; Tell 'only the settings are open'
    Again; Tell 'started again'; Shot "once-$once-settings"
  }
  App | Stop-Process; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process; Start-Sleep 2
}
