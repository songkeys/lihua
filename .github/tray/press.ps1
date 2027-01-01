# With the window closed, presses on the notification of a letter, in the notification center and as a banner.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\hand.ps1"
$mail = "$PSScriptRoot\mail.py"
$All = [Windows.Automation.Condition]::TrueCondition
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Board { [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra); }
'@
function WinN() { foreach ($k in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { [Board]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep 2 }
function Tops() { $A::RootElement.FindAll($Tree::Children, $All) }
function Lists() { Tops | ForEach-Object { "  $($_.Current.ClassName) | $($_.Current.Name) | $($_.Current.BoundingRectangle)" } | Write-Host }
function Runs($when) { Write-Host "${when}: $(@(App).Count) running, windows: $((Windows | ForEach-Object { $_.Current.Name }) -join ', ')" }
function Outside($what) { # A thing of the system, not of the app.
  $mine = (App | Select-Object -First 1).Id
  foreach ($w in Tops) {
    if ($w.Current.ProcessId -eq $mine -or $w.Current.ClassName -match 'Console|CASCADIA') { continue }
    foreach ($one in $w.FindAll($Tree::Descendants, $All)) { if ($one.Current.Name -match $what -and $one.Current.BoundingRectangle.Width -gt 0) { return $one } }
  }
}
function Opened($subject) {
  $seen = foreach ($w in Windows) { $w.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.Name -match $subject } | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType.','') | $($_.Current.Name)" } }
  Write-Host "names with '$subject' in the window:"; $seen | Select-Object -Unique -First 6 | ForEach-Object { "  $_" } | Write-Host
}

# What Windows draws itself is told to nobody, so by where it is on the screen: from the right, and from above or below.
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function At($x, $y) {
  [Mouse]::SetCursorPos($b.Width - $x, $(if ($y -lt 0) { $b.Height + $y } else { $y })) | Out-Null; Start-Sleep -Milliseconds 300
  [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}

Ready; Shot '0-start'; Lists

python $mail start "$got\greenmail.jar"
python $mail send 'The signs for the pier' 'Can we meet on Friday? Mei'
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
explorer.exe $link
$null = Wait 'Add Email Account…' 30; Start-Sleep 3; Keys '{ESC}'; Start-Sleep 1; At 512 12; Start-Sleep 1; Press 'Add Email Account…'; Start-Sleep 2; Press 'This device The copy'; Start-Sleep 1; Press 'Continue'; Start-Sleep 2
Fill 'My email is' 'anna@example.test'; Shot '1-address'; Press 'Continue'
if (!(Wait 'I know the server addresses' 20)) { Shot '1-stuck'; Lists; exit }
Press 'I know the server addresses'; Start-Sleep 1
foreach ($one in @('Receiving (IMAP)', '3143'), @('Sending (SMTP)', '3025')) {
  Fill "$($one[0]) Server" 'localhost'; Fill "$($one[0]) Port" $one[1]; Open "$($one[0]) Security"; Press 'None'; Start-Sleep 1
}
Fill 'password' 'paper-boat'; Press 'Add Account'
$null = Wait 'Unread, Mei Lin, The signs for the pier' 30; Start-Sleep 2; Shot '1-signed-in'

Write-Host '== pressed in the notification center'
CloseMain; Start-Sleep 2; Runs 'closed'
python $mail send 'Press me' 'And open the window.'; Start-Sleep 4
WinN; Shot '2-center'; At 179 278; Start-Sleep 4; Runs 'pressed'; Shot '3-pressed'; Opened 'And open the window'

Write-Host '== pressed as a banner'
CloseMain; Start-Sleep 1; WinN; Shot '4-before'
# GitHub's machines begin with do not disturb.
At 112 33; Start-Sleep 1; Shot '4-quiet'
WinN; Start-Sleep 1; Runs 'closed again'
python $mail send 'The lighthouse' 'Shall we go up?'; Start-Sleep 2; Shot '5-banner'; At 190 -110; Start-Sleep 4; Runs 'pressed'; Shot '6-pressed'; Opened 'Shall we go up'
