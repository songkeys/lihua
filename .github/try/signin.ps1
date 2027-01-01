# Signs in to a mailbox with the installed app, and then tries one part of it: what came with a letter, writing one, or
# a wrong password and a restart.
param([string]$got, [string]$part)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
$mail = "$PSScriptRoot\mail.py"
$Edit = [Windows.Automation.ControlType]::Edit
function Field($name) {
  $what = New-Object Windows.Automation.AndCondition (New-Object Windows.Automation.PropertyCondition ($A::NameProperty, $name)), (New-Object Windows.Automation.PropertyCondition ($A::ControlTypeProperty, $Edit))
  for ($i = 0; $i -lt 20; $i++) {
    foreach ($w in Windows) { $one = $w.FindFirst([Windows.Automation.TreeScope]::Descendants, $what); if ($one) { return $one } }
    Start-Sleep -Milliseconds 500
  }
  Write-Host "::warning::no field is called '$name'"
}
# With the keyboard, as people do.
function Fill($name, $text) {
  $one = Field $name
  if (!$one) { return }
  try { $one.SetFocus() } catch { Write-Host "::warning::'$name' takes no focus: $_" }
  Start-Sleep -Milliseconds 400
  [System.Windows.Forms.SendKeys]::SendWait('^a'); [System.Windows.Forms.SendKeys]::SendWait($text); Start-Sleep -Milliseconds 400
  $p = $null
  $is = if ($one.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $p.Current.Value } else { 'unknown' }
  Write-Host "filled '$name': $is"
}
function Open($name) {
  $one = Wait $name; if (!$one) { return }
  $p = $null
  if ($one.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { $p.Expand() } else { Press $name }
  Start-Sleep 1
}
# A dialog of Windows itself, which belongs to the app.
function Dialog($what) {
  Start-Sleep 3; Shot $what
  $d = Windows | Where-Object { $_.Current.ClassName -eq '#32770' } | Select-Object -First 1
  if (!$d) { foreach ($w in Windows) { $d = $w.FindFirst([Windows.Automation.TreeScope]::Children, (New-Object Windows.Automation.PropertyCondition ($A::ClassNameProperty, '#32770'))); if ($d) { break } } }
  Write-Host "$what dialog: $($d.Current.Name)"
}

python $mail start "$got\greenmail.jar"
$sheet = "$env:RUNNER_TEMP\Tide table.txt"; "High tide 07:42, low tide 13:55." | Out-File $sheet -Encoding utf8
python $mail send 'The signs for the pier' 'Hello Anna, the tide table is attached. Can we meet on Friday? Mei' $sheet

Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
explorer.exe $link
Press 'Add Email Account…'; Start-Sleep 2; Names 's1-place'; Shot 's1-place'
# First the way that is suggested, as far as one gets without a mailbox that lihua.app can reach.
Press 'Continue'; Field 'My email is' | Out-Null; Start-Sleep 1; Names 's1-lihua'; Shot 's1-lihua'; Press 'Back'; Start-Sleep 1
Press 'This device The copy'; Start-Sleep 1; Press 'Continue'; Start-Sleep 2; Names 's1-sheet'; Shot 's1-sheet'
Fill 'My email is' 'anna@example.test'; Press 'Continue'
Press 'I know the server addresses'; Start-Sleep 1; Names 's2-servers'; Shot 's2-servers'
foreach ($one in @('Receiving (IMAP)', '3143'), @('Sending (SMTP)', '3025')) {
  Fill "$($one[0]) Server" 'localhost'; Fill "$($one[0]) Port" $one[1]
  Open "$($one[0]) Security"; Shot "s3-$($one[1])"; Press 'None'; Start-Sleep 1
}
if ($part -eq 'restart') {
  Fill 'password' 'wrong'; Shot 's4-filled'; Press 'Add Account'; Start-Sleep 5; Shot 's5-refused'; Names 's5-refused'
  Get-Content "$out\s5-refused.txt" | Select-String 'did not|password' | ForEach-Object Line
}
Fill 'password' 'paper-boat'; Press 'Add Account'; Start-Sleep 2; Shot 's6-done'
$letter = Wait 'Unread, Mei Lin, The signs for the pier' 30
Write-Host "the letter is there: $($letter.Current.Name)"; Start-Sleep 3; Shot 's7-inbox'; Names 's7-inbox'
if (!$letter) { Get-Content "$out\s7-inbox.txt" | Select-Object -First 60; exit 1 }
cmdkey /list | Select-String -Context 0, 4 'Lihua'

if ($part -eq 'files') {
  Write-Host '== attachments'
  Press 'Unread, Mei Lin, The signs for the pier'; Start-Sleep 4; Shot 's8-letter'; Names 's8-letter'
  Get-Content "$out\s8-letter.txt" | Select-String 'Tide|Save|Reply|Anna' | ForEach-Object Line
  $file = Get-Content "$out\s8-letter.txt" | Select-String 'Button \| (.*Tide table.*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
  Write-Host "its attachment can be pressed as: $($file -join ' // ')"
  foreach ($one in $file) {
    if ($one -match 'Save|Download') {
      Press $one; Dialog 's10-save'; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 3
      Get-ChildItem $env:USERPROFILE -Recurse -Filter 'Tide table*' -ErrorAction SilentlyContinue | ForEach-Object { "saved: $($_.FullName) $((Get-FileHash $_.FullName).Hash.Substring(0, 16).ToLower())" }
    } else {
      Press $one; Start-Sleep 5; Shot 's9-opened'
      Get-CimInstance Win32_Process -Filter "Name='notepad.exe'" | ForEach-Object { "opened with: $($_.CommandLine)" }
      Get-Process notepad -ErrorAction SilentlyContinue | ForEach-Object { "its window: $($_.MainWindowTitle)"; $_ | Stop-Process }
    }
  }
}

if ($part -eq 'write') {
  Write-Host '== a letter to herself'
  Press 'Write'; Start-Sleep 3; Names 's11-write'
  [System.Windows.Forms.SendKeys]::SendWait('anna@example.test'); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('{TAB}'); Start-Sleep 1
  Fill 'Subject' 'Friday at the pier'
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait('Dear Anna, bring a coat. The tide table is attached.'); Start-Sleep 1; Shot 's12-written'
  Press 'Attach Files…'; Dialog 's13-attach'
  [System.Windows.Forms.SendKeys]::SendWait($sheet); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 3; Shot 's14-attached'; Names 's14-attached'
  Press 'Send'; Start-Sleep 3; Shot 's15-sent'
  python $mail wait 'Friday at the pier'
}

if ($part -eq 'restart') {
  Write-Host '== after a restart'
  $app = "$env:LOCALAPPDATA\Programs\Lihua"
  # Closing the window would leave it in the tray, and tray.ps1 quits it there.
  App | Stop-Process; Start-Sleep 2; Write-Host "still running: $(@(App).Count)"
  explorer.exe $link; Start-Sleep 8
  Start-Process notepad; Start-Sleep 3
  python $mail send 'After the restart' 'Did it have to ask for your password again?'
  for ($i = 0; $i -lt 8; $i++) { Start-Sleep 1; Shot "s15-told-$i" }
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process
  # What Windows itself says it was told, since it keeps quiet about it on a server.
  powershell -NoProfile -Command "[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime]; [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('io.github.songkeys.lihua') | ForEach-Object { 'told: ' + (`$_.Content.GetElementsByTagName('text') | ForEach-Object { `$_.InnerText }) }"
  Get-ItemProperty 'HKCU:\Software\Classes\AppUserModelId\*' -ErrorAction SilentlyContinue | Format-List PSChildName, DisplayName, IconUri
  $letter = Wait 'Unread, Mei Lin, After the restart' 40
  Write-Host "it came: $($letter.Current.Name)"; Shot 's16-restarted'; Names 's16-restarted'
  $env:Path += ";$app\nsh\assets\bin"
  lihua status; lihua list
  $id = (lihua show (lihua list --ids | Select-Object -Last 1) | Select-String 'att_\w+' | Select-Object -First 1).Matches[0].Value; lihua attachment $id
  python $mail folders
  Get-ChildItem "$env:APPDATA\Lihua", "$env:LOCALAPPDATA\Lihua" -Recurse -Depth 3 -ErrorAction SilentlyContinue | Select-Object FullName, Length | Format-Table -AutoSize | Out-String -Width 200
}
