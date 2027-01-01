# How often the first word in a fresh answer loses letters, once Microsoft's Pinyin has started: twenty answers in turn, and
# as many words into fields of Windows itself. Keys come as from a keyboard.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Real {
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint how);
  static void Put(int key, bool down) { keybd_event((byte)key, (byte)MapVirtualKey((uint)key, 0), down ? 0u : 2u, UIntPtr.Zero); }
  public static void Key(int key) { Put(key, true); Thread.Sleep(40); Put(key, false); Thread.Sleep(110); }
  public static void Control(int key) { Put(0x11, true); Thread.Sleep(60); Key(key); Put(0x11, false); Thread.Sleep(110); }
  public static void Type(string letters) { foreach (char c in letters.ToUpperInvariant()) Key(c); }
}
'@
function Text() {
  $one = $A::FocusedElement; $p = $null
  $text = if ($one.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$p)) { $p.DocumentRange.GetText(300) }
    elseif ($one.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $p.Current.Value } else { '(no text)' }
  "[$($text -replace "[\r\n]+", ' / ')] in '$($one.Current.Name)'"
}
function Alone() { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force }
$space = 0x20; $escape = 0x1B; $back = 8
Privacy
$t = Get-Date; Add-WindowsCapability -Online -Name 'Language.Basic~~~zh-CN~0.0.1.0' | Out-Null; Write-Host "the keyboard took $([int]((Get-Date) - $t).TotalSeconds) s"
Set-WinUserLanguageList zh-CN -Force; Set-Culture zh-CN; Start-Sleep 3
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Alone
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"; Start-Sleep 12; Alone
Press 'Try with Sample Emails'; Start-Sleep 5
$rows = 'Zhou Yang', 'Auntie', 'Amara Okafor'
$torn = 0
for ($i = 0; $i -le 20; $i++) {
  Alone
  $one = Row $rows[$i % 3]; if (!$one) { continue }
  On $one; Start-Sleep 2
  [Real]::Control(0x52); Start-Sleep -Milliseconds $(if ($i % 2) { 1000 } else { 3000 })
  $before = Text
  [Real]::Type('nihao'); Start-Sleep -Milliseconds 700; Shot "a$i"
  [Real]::Key($space); Start-Sleep -Milliseconds 700; $text = Text
  if ($i -and $text -notmatch '^\[\u4F60\u597D\]') { $torn++ }
  Write-Host "$i$(if (!$i) { ' (the first word of all)' }) $($rows[$i % 3]), before: $before, after: $text"
  [Real]::Control(0x41); [Real]::Key($back); Start-Sleep -Milliseconds 300
  [Real]::Key($escape); Start-Sleep -Milliseconds 700; [Real]::Key($escape); Start-Sleep -Milliseconds 700
}
Write-Host "torn in Lihua: $torn of 20"
App | Stop-Process; Start-Sleep 1
$log = "$out\native.txt"
$form = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "$PSScriptRoot\native.ps1", $log
Start-Sleep 12; Alone
$torn = 0
for ($i = 1; $i -le 20; $i++) {
  Alone
  [Hand]::Click(1500, $(if ($i % 2) { 155 } else { 260 }), 1); Start-Sleep -Milliseconds 1000
  [Real]::Type('nihao'); Start-Sleep -Milliseconds 700; if ($i -lt 4) { Shot "n$i" }
  [Real]::Key($space); Start-Sleep -Milliseconds 900
  $text = Get-Content "$log.now" -Raw -Encoding utf8
  if ($text -notmatch '^(\u4F60\u597D\|\||\|\u4F60\u597D\|)') { $torn++ }
  Write-Host "$i a field of Windows: $text"
  [Real]::Control(0x41); [Real]::Key($back); Start-Sleep -Milliseconds 400
}
Write-Host "torn in fields of Windows: $torn of 20"
$form | Stop-Process
