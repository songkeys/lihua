# Sends answers in the middle of a word, with keys as from a keyboard: with Microsoft's Pinyin, or in Korean, where the last
# syllable is always open. WRITES says which of the two: zh-CN or ko-KR. Windows and Lihua stay in English.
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
function Written($when) {
  $one = $A::FocusedElement; $p = $null
  $text = if ($one.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$p)) { $p.DocumentRange.GetText(300) }
    elseif ($one.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $p.Current.Value } else { '(no text)' }
  Write-Host "$when`: [$($text -replace "[\r\n]+", ' / ')] in $($one.Current.ControlType.ProgrammaticName) '$($one.Current.Name)'"
}
function Alone() { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force }
$space = 0x20; $escape = 0x1B; $enter = 0x0D; $tab = 9; $hangul = 0x15
Privacy
$lang = $env:WRITES; $korean = $lang -eq 'ko-KR'
$t = Get-Date; Add-WindowsCapability -Online -Name "Language.Basic~~~$lang~0.0.1.0" | Out-String | Write-Host; Write-Host "the keyboard took $([int]((Get-Date) - $t).TotalSeconds) s"
Set-WinUserLanguageList $lang -Force; Set-Culture $lang; Start-Sleep 3
Write-Host "keyboards: $((Get-WinUserLanguageList | ForEach-Object { $_.InputMethodTips }) -join ' ')"
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
$with = "$PSScriptRoot\$($env:BUNDLE).nshc"; if (Test-Path $with) { Copy-Item $with "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
Alone
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"; Start-Sleep 10; Alone
Press 'Try with Sample Emails'; Start-Sleep 5
# A few words, the last of which is still open.
function Some() { if ($korean) { [Real]::Type('dkssudgktpdy') } else { [Real]::Type('nihao'); [Real]::Key($space); Start-Sleep 1; [Real]::Type('haode') }; Start-Sleep 1 }
function Answer($who) { Alone; Keys '^1'; Start-Sleep 1; $one = Row $who; On $one; Start-Sleep 2; Keys '^r'; Start-Sleep 2 }
# What lies in Done now, where the last answer is on top.
function Sent($name) { Start-Sleep 1; Shot "$name-a"; Keys '^3'; Start-Sleep 2; Shot "$name-b" }

Answer 'Zhou Yang'
if ($korean) { [Real]::Type('dk'); Start-Sleep 1; Written 'dk before the key for Hangul'; [Real]::Key(8); [Real]::Key(8); [Real]::Key($hangul); Start-Sleep 1 }
Some; Shot 's1-open'; Written 'a word still open'; $one = Find 'Send'; On $one; Sent 's1-mouse'
Answer 'Auntie'; Some; Press 'Send'; Sent 's2-pressed'
Answer 'Amara Okafor'; Some; [Real]::Control($enter); Start-Sleep 1; Shot 's3-once'; Written 'Ctrl+Enter once'; [Real]::Key($space); Start-Sleep 1; Written 'and space'; [Real]::Control($enter); Sent 's3-again'
if ($korean) {
  Answer 'Leslie Grant'; [Real]::Type('dkssud'); [Real]::Key($space); [Real]::Type('dkssud'); [Real]::Key(0xBE); [Real]::Type('dkssud'); Start-Sleep 1; Written 'two words and a stop'
  [Real]::Key($enter); Start-Sleep 1; Written 'Enter once'; [Real]::Type('dkssud'); Start-Sleep 1; Shot 'r1-return'; Written 'and one more word'
  Keys '{ESC}'; Start-Sleep 1
}
Keys '^n'; Start-Sleep 2
if ($korean) {
  [Real]::Type('xhd'); Start-Sleep 1; Shot 't1-to'; Written 'xhd in To'; [Real]::Key($tab); Start-Sleep 1
  [Real]::Type('dkssud'); Start-Sleep 1; Shot 't2-subject'; Written 'dkssud in the subject'; [Real]::Key($enter); Start-Sleep 1; Written 'and Enter'
  [Real]::Type('dkssud'); Start-Sleep 1; [Real]::Key($enter); Start-Sleep 1; [Real]::Type('dkssudgktpdy'); Start-Sleep 1; Shot 't3-text'; Written 'two lines'
}
Keys '{ESC}'; Start-Sleep 1; Keys '{ESC}'; Start-Sleep 1
Keys '^f'; Start-Sleep 1; if ($korean) { [Real]::Type('dkssud') } else { [Real]::Type('mao') }; Start-Sleep 2; Shot 'u1-search'; Written 'in the search'
App | Stop-Process
