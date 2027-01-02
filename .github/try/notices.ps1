# notices.ps1 <folder with Lihua-setup.exe and greenmail.jar>: what Windows shows of new mail, and what its buttons do.
# Windows tells nobody what it draws there, so they are pressed by where they are: the third of its width, from the right.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\hand.ps1"
$mail = "$PSScriptRoot\mail.py"; $post = "$PSScriptRoot\post.py"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Board {
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
}
'@
function WinN() { foreach ($k in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { [Board]::keybd_event($k[0], 0, $k[1], [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep 2 }
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function At($x, $y) {
  [Mouse]::SetCursorPos($b.Width - $x, $(if ($y -lt 0) { $b.Height + $y } else { $y })) | Out-Null; Start-Sleep -Milliseconds 400
  [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
function Front() { $id = 0; [Board]::GetWindowThreadProcessId([Board]::GetForegroundWindow(), [ref]$id) | Out-Null; (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName }
# Windows lets a program bring another to the front only right after a key, and Alt alone does nothing else.
function Work() {
  if ((Front) -eq 'notepad') { return }
  $n = Get-Process notepad -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
  [Board]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [Board]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
  if ($n) { [Board]::SetForegroundWindow($n.MainWindowHandle) | Out-Null }; Start-Sleep -Milliseconds 500
  if ((Front) -ne 'notepad') { Write-Host "::warning::in front is $(Front), not what the user is at" }
}
function Of($subject) { python "$PSScriptRoot\of.py" $subject }
# Somebody writes, and the button that is so far from the right and from below is pressed, if any is named.
function Told($kind, $subject, $shot, $x, $y) {
  Work; python $post $kind $subject; Start-Sleep 4; Shot $shot
  if ($x) { At $x $y; Start-Sleep 3; Shot "$shot-pressed"; Write-Host "in front $(Front), the letter is $(Of $subject)" } else { Start-Sleep 7 }
}

Ready; Shot '0-ready'
python $mail start "$got\greenmail.jar"; python $post friend 'The signs for the pier'
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
New-Item 'HKCU:\Software\Classes\claude\shell\open\command' -Force | Out-Null
Set-ItemProperty 'HKCU:\Software\Classes\claude' '(default)' 'URL:Claude'; Set-ItemProperty 'HKCU:\Software\Classes\claude' 'URL Protocol' ''
Set-ItemProperty 'HKCU:\Software\Classes\claude\shell\open\command' '(default)' "`"$((Get-Command python).Source)`" `"$PSScriptRoot\asked.py`" `"%1`""
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
$null = Wait 'Add Email Account…' 30; Start-Sleep 3; Press 'Add Email Account…'; Start-Sleep 2; Press 'This device The copy'; Start-Sleep 1; Press 'Continue'; Start-Sleep 2
Fill 'My email is' 'anna@example.test'; Press 'Continue'
if (!(Wait 'I know the server addresses' 20)) { Shot '0-stuck'; exit }
Press 'I know the server addresses'; Start-Sleep 1
foreach ($one in @('Receiving (IMAP)', '3143'), @('Sending (SMTP)', '3025')) {
  Fill "$($one[0]) Server" 'localhost'; Fill "$($one[0]) Port" $one[1]; Open "$($one[0]) Security"; Press 'None'; Start-Sleep 1
}
Fill 'password' 'paper-boat'; Press 'Add Account'
$null = Wait 'Unread, Mei Lin, The signs for the pier' 30; Start-Sleep 2; Shot '0-signed-in'
1..40 | ForEach-Object { 'Words of the user.' } | Set-Content "$env:RUNNER_TEMP\notes.txt"; Start-Process notepad "$env:RUNNER_TEMP\notes.txt"; Start-Sleep 3
# GitHub's machines begin with do not disturb. Its button is one of those in the notification center that can be on.
function Quiet() {
  foreach ($w in $A::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
    if ($w.Current.Name -notmatch 'otification') { continue }
    foreach ($one in $w.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
      $p = $null
      if ($one.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$p)) {
        Write-Host "  in '$($w.Current.Name)': '$($one.Current.Name)' is $($p.Current.ToggleState)"
        if ($p.Current.ToggleState -eq 'On' -and $one.Current.Name -match 'disturb') { return $p }
      }
    }
  }
}
WinN; Shot '0-center'
for ($i = 0; $i -lt 3; $i++) { $p = Quiet; if (!$p) { break }; $p.Toggle(); Start-Sleep 2 }
if ($i -eq 0) { Write-Host "::warning::no button for do not disturb: $(($A::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) -join ', ')"; Keys ' '; Start-Sleep 1 }
Shot '0-loud'; WinN
. "$PSScriptRoot\presses.ps1"
WinN; Shot '9-center'
Get-ChildItem "$env:APPDATA", "$env:LOCALAPPDATA" -Recurse -Filter app.log -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Tail 20 }
exit 0
