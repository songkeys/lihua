# Installs what Package made, as somebody does who has never seen Lihua, and goes through it.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Privacy

Write-Host "== $((Get-CimInstance Win32_OperatingSystem).Caption) $env:PROCESSOR_ARCHITECTURE"
$began = Get-Date
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Write-Host "installed in $([int]((Get-Date) - $began).TotalSeconds) s"
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if ($env:PROCESSOR_ARCHITECTURE -eq 'AMD64') { Remove-Item HKCU:\Environment -Recurse; Write-Host "there is a user's own environment: $(Test-Path HKCU:\Environment)" }
Get-ChildItem $app -Recurse -Depth 1 | Select-Object FullName, Length | Format-Table -AutoSize | Out-String -Width 200
"{0:N0} MB" -f ((Get-ChildItem $app -Recurse | Measure-Object Length -Sum).Sum / 1MB)
Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -match 'Lihua' | Format-List DisplayName, DisplayVersion, Publisher, DisplayIcon, UninstallString, EstimatedSize
$link = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'Lihua*.lnk' | Select-Object -First 1
Write-Host "start menu: $($link.FullName)"

Start-Process $link.FullName
Start-Sleep 12; Shot '1-greeting'; Names '1-greeting'
Press 'Try with Sample Emails'; Start-Sleep 5; Shot '2-sample'; Names '2-sample'
# A letter with a picture among its words, and the card of who wrote it.
Press 'Unread, Mei Lin, Harbour Museum'; Start-Sleep 4; Shot '2-picture'
Press 'Mei Lin, mei@northlane.example'; Start-Sleep 2; Shot '2-card'
[System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
Get-ChildItem "$env:APPDATA\Lihua\sample" -Recurse -Filter *.png | Select-Object -First 3 | ForEach-Object FullName
# Pushes the third letter of the list to the left as a flick of two fingers does, with the glide that Windows adds.
$w = (Windows | Select-Object -First 1).Current.BoundingRectangle
[Mouse]::SetCursorPos($w.X + 220, $w.Y + 330) | Out-Null; Start-Sleep 1
[Mouse]::Flick(50, 45); Shot '2-pushed'; Start-Sleep 2; Shot '2-let-go'; Names '2-let-go'
$seen = Get-Content "$out\2-let-go.txt"
Write-Host "after the flick: $(($seen | Select-String 'Zhou Yang') -join ' // ')"
Write-Host "deleted: $([bool]($seen | Select-String 'is deleted'))"
[Mouse]::SetCursorPos($w.X + 900, $w.Y + 20) | Out-Null
Press 'Settings'; Start-Sleep 4; Shot '3-settings'; Names '3-settings'
Press 'AI assistants'; Start-Sleep 3; Shot '4-assistants'; Names '4-assistants'
Press 'Install'; Start-Sleep 5; Shot '5-installed'; Names '5-installed'

$key = Get-Item HKCU:\Environment
Write-Host "user path ($($key.GetValueKind('Path'))): $($key.GetValue('Path', '', 'DoNotExpandEnvironmentNames'))"
# As a shell that is opened from now on has it.
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
Write-Host "found at: $((Get-Command lihua -ErrorAction SilentlyContinue).Source)"
lihua --version
lihua status
lihua list --help | Select-Object -First 3
lihua skill | Select-String 'If the shell' | ForEach-Object { ($_ -split 'If the shell')[1].Substring(0, 140) }
Get-ChildItem "$env:USERPROFILE\.claude\skills", "$env:USERPROFILE\.agents\skills", "$env:USERPROFILE\.codex\skills" -Recurse -ErrorAction SilentlyContinue | Select-Object FullName | Format-Table -AutoSize | Out-String -Width 200
# What Explorer starts has heard of it.
"@echo off`r`nwhere lihua > `"$out\explorer.txt`" 2>&1" | Out-File "$env:RUNNER_TEMP\probe.cmd" -Encoding ascii
explorer.exe "$env:RUNNER_TEMP\probe.cmd"; Start-Sleep 6
Write-Host "a program that Explorer starts finds it at: $(Get-Content "$out\explorer.txt" -ErrorAction SilentlyContinue)"

Get-Process Lihua | Format-Table Id, @{ n = 'MB'; e = { [int]($_.WorkingSet64 / 1MB) } }, MainWindowTitle, Path | Out-String -Width 200
Get-ChildItem "$env:APPDATA", "$env:LOCALAPPDATA" -Directory -Recurse -Depth 1 -ErrorAction SilentlyContinue | Where-Object FullName -match 'ihua' | Select-Object FullName | Format-Table -AutoSize | Out-String -Width 200
App | Stop-Process
