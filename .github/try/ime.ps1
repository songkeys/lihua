# Writing Chinese with Microsoft's Pinyin, as most who read Chinese on Windows do it, with keys as from a keyboard: where
# the choices stand, and what Escape, Enter and the numbers do meanwhile. Only the part of the language with the keyboard
# is installed: all of it took from nine to thirty-six minutes on Windows 11 on ARM, and more on Windows Server. So
# Windows and Lihua stay in English.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Real {
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint how);
  public static void Key(int key) {
    var scan = (byte)MapVirtualKey((uint)key, 0);
    keybd_event((byte)key, scan, 0, UIntPtr.Zero); Thread.Sleep(40); keybd_event((byte)key, scan, 2, UIntPtr.Zero); Thread.Sleep(110);
  }
  public static void Type(string letters) { foreach (char c in letters.ToUpperInvariant()) { Said.Add(Clock.ElapsedMilliseconds + " " + c); Key(c); } }

  // Which window is in front, and which one has the keys, whenever that changes: an input method may bring one of its own.
  public static readonly System.Collections.Concurrent.BlockingCollection<string> Said = new System.Collections.Concurrent.BlockingCollection<string>();
  static readonly System.Diagnostics.Stopwatch Clock = System.Diagnostics.Stopwatch.StartNew();
  [StructLayout(LayoutKind.Sequential)] struct Info { public int size, flags; public IntPtr active, focus, capture, menu, moving, caret; public int l, t, r, b; }
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Info info);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int size);
  static string Name(IntPtr window) { var name = new System.Text.StringBuilder(200); GetClassName(window, name, 200); return name.ToString(); }
  public static void Watch() {
    var thread = new Thread(() => {
      for (var was = ""; ; Thread.Sleep(5)) {
        var info = new Info(); info.size = Marshal.SizeOf(typeof(Info)); GetGUIThreadInfo(0, ref info);
        var now = "in front: " + Name(GetForegroundWindow()) + ", keys: " + Name(info.focus);
        if (now != was) Said.Add(Clock.ElapsedMilliseconds + " " + now);
        was = now;
      }
    });
    thread.IsBackground = true; thread.Start();
  }
}
'@
function Written($when) {
  $one = $A::FocusedElement; $p = $null
  $text = if ($one.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$p)) { $p.DocumentRange.GetText(300) }
    elseif ($one.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $p.Current.Value } else { '(no text)' }
  Write-Host "$when`: [$($text -replace "[\r\n]+", ' / ')] in $($one.Current.ControlType.ProgrammaticName) '$($one.Current.Name)'"
}
# A prompt about Linux that these machines open some time.
function Alone() { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force }
$space = 0x20; $escape = 0x1B; $enter = 0x0D; $back = 8; $tab = 9; $comma = 0xBC
Privacy
$t = Get-Date; Add-WindowsCapability -Online -Name 'Language.Basic~~~zh-CN~0.0.1.0' | Out-String | Write-Host; Write-Host "the keyboard took $([int]((Get-Date) - $t).TotalSeconds) s"
Set-WinUserLanguageList zh-CN -Force; Set-Culture zh-CN; Start-Sleep 3
Write-Host "keyboards: $((Get-WinUserLanguageList | ForEach-Object { $_.InputMethodTips }) -join ' ')"
# With FIRST=system the first word of all goes into a field of Windows itself, for the input method starts with that.
if ($env:FIRST -eq 'system') {
  $log = "$out\native.txt"
  $form = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "$PSScriptRoot\native.ps1", $log
  Start-Sleep 12; Alone; [Hand]::Click(1500, 150, 1); Start-Sleep 2
  foreach ($time in 'first', 'second') {
    [Real]::Type('nihao'); Start-Sleep 2; Shot "h-$time"; [Real]::Key($space); Start-Sleep 1
    Write-Host "in a field of Windows, the $time word: $(Get-Content "$log.now" -Raw -Encoding utf8)"
  }
  $form | Stop-Process; Start-Sleep 1
}
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
$with = "$PSScriptRoot\$($env:BUNDLE).nshc"; if (Test-Path $with) { Copy-Item $with "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
Alone
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"; Start-Sleep 10; Alone
$title, $who = 'Lihua', 'Zhou Yang'
if (Find '先用示例邮件试试') { $title, $who = '李华', '周扬'; Press '先用示例邮件试试' } else { Press 'Try with Sample Emails' }
Start-Sleep 5
$one = Row $who; On $one; Start-Sleep 4; Alone
Keys '^r'; Start-Sleep 3; Written 'an answer'
[Real]::Watch(); Start-Sleep 1; [Real]::Type('nihao'); Start-Sleep 2; Shot 'i1-composing'; Written 'nihao'
[Real]::Said.ToArray() | ForEach-Object { "  $_" } | Write-Host
[Real]::Key($space); Start-Sleep 1; [Real]::Key($comma); Start-Sleep 1; Shot 'i2-chosen'; Written 'space and a comma'
[Real]::Type('zhouliujian'); Start-Sleep 2; Shot 'i3-long'; [Real]::Key($escape); Start-Sleep 2; Shot 'i4-escape'; Written 'zhouliujian and Escape'
[Real]::Type('ceshi'); Start-Sleep 1; [Real]::Key($enter); Start-Sleep 1; Shot 'i5-enter'; Written 'ceshi and Enter'
[Real]::Type('haode'); Start-Sleep 1; [Real]::Key(0x32); Start-Sleep 1; Written 'haode and 2'
[Real]::Type('maom'); Start-Sleep 1; [Real]::Key($back); Start-Sleep 1; [Real]::Key($space); Start-Sleep 1; Shot 'i6-back'; Written 'maom, back and space'
[Real]::Type('dianji'); Start-Sleep 1; $b = (Its $title).Current.BoundingRectangle; [Hand]::Click([int]($b.X + $b.Width * 0.6), [int]($b.Y + 90), 1); Start-Sleep 2; Shot 'i7-beside'; Written 'dianji and a press beside it'
Keys '{ESC}'; Start-Sleep 1; Keys '{ESC}'; Start-Sleep 1; Shot 'i8-closed'
Alone
$one = Row 'Auntie'; On $one; Start-Sleep 3; Keys '^r'; Start-Sleep 3; [Real]::Type('nihao'); Start-Sleep 2; Shot 'i9-another'; [Real]::Key($space); Start-Sleep 1; Written 'nihao in another answer'
Keys '{ESC}'; Start-Sleep 1; Keys '{ESC}'; Start-Sleep 1; Alone
Keys '^f'; Start-Sleep 1; [Real]::Type('mao'); Start-Sleep 2; Shot 'j1-search'; Written 'mao in the search'
[Real]::Key($space); Start-Sleep 3; Shot 'j2-found'; Written 'and space'
Keys '{ESC}'; Start-Sleep 1; Keys '{ESC}'; Start-Sleep 1
$one = Row $who; On $one; Start-Sleep 2; [Real]::Type('r'); Start-Sleep 2; Shot 'j3-letter'; Written 'r in the list'
Keys '{ESC}'; Start-Sleep 1
Keys '^n'; Start-Sleep 2; [Real]::Type('xiaoyi'); Start-Sleep 2; Shot 'k1-to'; [Real]::Key($space); Start-Sleep 2; Shot 'k2-to'; Written 'xiaoyi in To'
[Real]::Key($enter); Start-Sleep 1; [Real]::Key($tab); Start-Sleep 1; Written 'after Enter and Tab'; [Real]::Type('zhouliu'); Start-Sleep 1; [Real]::Key($space); Start-Sleep 1; Shot 'k3-subject'; Written 'zhouliu'
Keys '{ESC}'; Start-Sleep 2
$one = Row $who; On $one; Start-Sleep 1; Alone
Keys '^l'; Start-Sleep 2; [Real]::Type('zhouwu'); Start-Sleep 1; Shot 'l1-later'; [Real]::Key($space); Start-Sleep 2; Shot 'l2-later'; Written 'zhouwu in Later'
Keys '{ESC}'; Start-Sleep 1; Keys '{ESC}'; Start-Sleep 1
Keys '^k'; Start-Sleep 2; [Real]::Type('shezhi'); Start-Sleep 1; [Real]::Key($space); Start-Sleep 2; Shot 'l3-palette'; Written 'shezhi in the palette'
App | Stop-Process
