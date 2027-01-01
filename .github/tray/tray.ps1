# Signs in with the installed app, closes its window, and sees what the tray has and does then.
param([string]$got, [string]$lang = 'en')
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\hand.ps1"
$mail = "$PSScriptRoot\mail.py"
# The icon, which Windows keeps behind an arrow until somebody pulls it out.
function Icon() {
  for ($i = 0; $i -lt 3; $i++) {
    foreach ($w in $A::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition)) {
      if ($w.Current.ClassName -notmatch 'Shell_TrayWnd|Overflow') { continue }
      $one = $w.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match '^Lihua' -and $_.Current.AutomationId -match 'NotifyItemIcon|^$' -and $_.Current.ClassName -match 'NotifyIcon|SystemTray' } | Select-Object -First 1
      if ($one -and $one.Current.BoundingRectangle.Width -gt 0) { return $one }
    }
    $bar = $A::RootElement.FindFirst($Tree::Children, (Is $A::ClassNameProperty 'Shell_TrayWnd'))
    $arrow = $bar.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match 'hidden icons' } | Select-Object -First 1
    if ($arrow) { Click $arrow } else { Write-Host 'there is no arrow'; $bar.FindAll($Tree::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "  $($_.Current.ClassName) | $($_.Current.AutomationId) | $($_.Current.Name)" } | Write-Host }
    Start-Sleep 2
  }
}
# With the keys, for the menu tells its items to nobody.
function Menu($shot, $item) {
  $icon = Icon; if (!$icon) { Write-Host '::warning::there is no icon'; return }
  Click $icon -second; Start-Sleep 1.5; Shot $shot
  Keys @{ 'Open Lihua' = '{DOWN}{ENTER}'; 'New Email' = '{DOWN}{DOWN}{ENTER}'; 'Quit Lihua' = '{UP}{ENTER}' }[$item]
}
function Told() { powershell -NoProfile -Command "[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime]; [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('io.github.songkeys.lihua') | ForEach-Object { 'told: ' + ((`$_.Content.GetElementsByTagName('text') | ForEach-Object { `$_.InnerText }) -join ' | ') }" }
function Runs($when) { Write-Host "${when}: $(@(App).Count) running, windows: $((Windows | ForEach-Object { $_.Current.Name }) -join ', ')" }
function SendOne($subject) {
  Press 'Write'; Start-Sleep 2; Keys 'anna@example.test'; Start-Sleep 1; Keys '{TAB}'; Start-Sleep 1
  Fill 'Subject' $subject; Keys '{ENTER}'; Start-Sleep 1; Keys 'Bring a coat.'; Start-Sleep 1; Press 'Send'; Start-Sleep 1
}

Ready; Shot '0-start'
python $mail start "$got\greenmail.jar"
python $mail send 'The signs for the pier' 'Can we meet on Friday? Mei'
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
explorer.exe $link
$null = Wait 'Add Email Account…'; Start-Sleep 2
Write-Host '== without a mailbox closing is quitting'
CloseMain; Start-Sleep 4; Runs 'closed before there was a mailbox'
explorer.exe $link
Press 'Add Email Account…'; Start-Sleep 2; Press 'This device The copy'; Start-Sleep 1; Press 'Continue'; Start-Sleep 2
Fill 'My email is' 'anna@example.test'; Press 'Continue'; Press 'I know the server addresses'; Start-Sleep 1
foreach ($one in @('Receiving (IMAP)', '3143'), @('Sending (SMTP)', '3025')) {
  Fill "$($one[0]) Server" 'localhost'; Fill "$($one[0]) Port" $one[1]; Open "$($one[0]) Security"; Press 'None'; Start-Sleep 1
}
Fill 'password' 'paper-boat'; Press 'Add Account'
$null = Wait 'Unread, Mei Lin, The signs for the pier' 30; Start-Sleep 2; Shot '1-signed-in'

Write-Host '== the window is closed'
CloseMain; Start-Sleep 3; Runs 'closed'; Shot '2-closed'; Told
$icon = Icon; Shot '3-icon'; Write-Host "the icon: $($icon.Current.Name)"; Keys '{ESC}'; Start-Sleep 1
python $mail send 'After closing' 'Does this come in without a window?'; Start-Sleep 5; Shot '4-told'; Told
python $mail send 'Press me' 'And open the window.'; Start-Sleep 4
$toast = $A::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -eq 'Windows.UI.Core.CoreWindow' -and $_.Current.Name -match 'notification' } | Select-Object -First 1
if ($toast) { Write-Host "the notification: $($toast.Current.Name)"; Click $toast; Start-Sleep 3; Runs 'pressed on the notification'; Shot '4-pressed'; CloseMain; Start-Sleep 2 } else { Write-Host 'no notification is on the screen'; $A::RootElement.FindAll($Tree::Children, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "  $($_.Current.ClassName) | $($_.Current.Name)" } | Write-Host }

Write-Host '== a click on the icon'
$icon = Icon; if ($icon) { Click $icon }; Start-Sleep 3; Runs 'clicked'; Shot '5-back'
Write-Host '== its menu'
CloseMain; Start-Sleep 2; Menu '6-menu' 'New Email'; Start-Sleep 3; Runs 'New Email'; Shot '7-new'; Keys '{ESC}'; Start-Sleep 1
Write-Host '== a letter that is about to leave'
SendOne 'Left in a hurry'; CloseMain; Start-Sleep 1; Runs 'closed at once'; python $mail wait 'Left in a hurry'
Write-Host '== started again'
explorer.exe $link; Start-Sleep 4; Runs 'started again'; CloseMain; Start-Sleep 2; Told
Menu '8-menu' 'Quit Lihua'; Start-Sleep 4; Runs 'Quit Lihua'
explorer.exe $link; $null = Wait 'Write'; Start-Sleep 2; SendOne 'Quit at once'; Menu '8-quit' 'Quit Lihua'
for ($i = 1; $i -le 8; $i++) { Start-Sleep 1; if (!@(App).Count) { break } }; Runs "$i s after Quit with a letter about to leave"; python $mail wait 'Quit at once'

Write-Host '== whoever wants closing to be quitting'
explorer.exe $link; $null = Wait 'Write'; Start-Sleep 2; Press 'Settings'; Start-Sleep 3; Shot '9-settings'; Names '9-settings'
Get-Content "$out\9-settings.txt" | Select-String 'window|tray|login' | ForEach-Object Line
$what = New-Object Windows.Automation.AndCondition (Is $A::NameProperty 'Keep running when the window is closed'), (Is $A::ControlTypeProperty ([Windows.Automation.ControlType]::Button))
foreach ($w in Windows) { $one = $w.FindFirst($Tree::Descendants, $what); if ($one) { $p = $null
  if ($one.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); 'switched off' } elseif ($one.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); 'switched off' } else { Click $one; 'clicked on the switch' } } }
Start-Sleep 1; Shot '10-off'
foreach ($w in Windows) { if ($w.Current.Name -eq 'Settings' -and $w.TryGetCurrentPattern([Windows.Automation.WindowPattern]::Pattern, [ref]$p)) { $p.Close() } }
Start-Sleep 1; SendOne 'And this one too'; CloseMain
for ($i = 0; $i -lt 8; $i++) { Start-Sleep 2; if (!@(App).Count) { break } }
Runs "$(2 * ($i + 1)) s after closing"; python $mail wait 'And this one too'
