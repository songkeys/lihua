# What Return and Tab do in the system's own fields while a Korean syllable is open, with keys as from a keyboard.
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
$tab = 9; $enter = 0x0D; $hangul = 0x15
Privacy
Add-WindowsCapability -Online -Name 'Language.Basic~~~ko-KR~0.0.1.0' | Out-Null
Set-WinUserLanguageList ko-KR -Force; Start-Sleep 3
Write-Host "keyboards: $((Get-WinUserLanguageList | ForEach-Object { $_.InputMethodTips }) -join ' ')"
$log = "$out\native.txt"; $from = "$PSScriptRoot\native.ps1"
$form = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', $from, $log
function Now($when) { Start-Sleep 1; Write-Host "native, $when`: $(Get-Content "$log.now" -Raw -Encoding utf8)" }
Start-Sleep 10; Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force
Shot 'n0'; [Hand]::Click(1500, 150, 1); Start-Sleep 1
[Real]::Type('dk'); Now 'dk'
$latin = (Get-Content "$log.now" -Raw -Encoding utf8).StartsWith('dk'); [Real]::Key(8); [Real]::Key(8); if ($latin) { [Real]::Key($hangul) }; Start-Sleep 1; Now 'nothing'
[Real]::Type('xhd'); Now 'xhd'; Shot 'n1'; [Real]::Key($tab); Now 'Tab'
[Real]::Type('dkssud'); Now 'dkssud'; Shot 'n2'; [Real]::Key($enter); Now 'Enter'; [Real]::Type('dkssud'); Now 'dkssud'; Shot 'n3'
Write-Host "the keys that came: $((Get-Content $log) -join ', ')"
$form | Stop-Process
