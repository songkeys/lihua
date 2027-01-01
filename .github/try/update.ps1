# Lets the installed app find the 0.1.1 of feed.sh, restarts it with its button, looks what is there then, and uninstalls it.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Privacy
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if (!(Test-Path $app)) { Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait }
Copy-Item now\Lihua\nsh\assets\nsh-updater.json "$app\nsh\assets\nsh-updater.json"
Copy-Item now\Lihua\nsh\app.json "$app\nsh\app.json"
$server = Start-Process python -ArgumentList '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', 'feed' -PassThru -RedirectStandardError "$out\served.txt" -WindowStyle Hidden
# An assistant has the command open all the while.
$busy = New-Object Diagnostics.ProcessStartInfo "$app\nsh\assets\bin\lihua.exe", 'mcp'
$busy.RedirectStandardInput = $true; $busy.RedirectStandardOutput = $true; $busy.UseShellExecute = $false
$assistant = [Diagnostics.Process]::Start($busy)
Start-Process "$app\Lihua.exe"
if (Wait 'Try with Sample Emails' 40) { Press 'Try with Sample Emails' }
$ready = Wait 'Settings, Lihua 0.1.1 is ready' 90
Write-Host "it says: $($ready.Current.Name)"
Names '6-update'; Shot '6-update'
Get-Content "$out\served.txt"
$before = (App).Id
Press 'Settings, Lihua 0.1.1 is ready'; Start-Sleep 4; Shot '7-restart'
$began = Get-Date
Press 'Restart to Update'
while ((App) -and (App).Id -contains $before -and ((Get-Date) - $began).TotalSeconds -lt 60) { Start-Sleep -Milliseconds 200 }
Write-Host "the old one was gone after $(((Get-Date) - $began).TotalSeconds) s"
while (!(App | Where-Object { $_.Id -ne $before -and $_.MainWindowHandle }) -and ((Get-Date) - $began).TotalSeconds -lt 60) { Start-Sleep -Milliseconds 200 }
Write-Host "the new one had a window after $(((Get-Date) - $began).TotalSeconds) s"
Start-Sleep 10; Shot '8-updated'; Names '8-updated'
Press 'Settings'; Start-Sleep 4; Shot '9-version'; Names '9-version'
Write-Host "on the disk it is $((Get-Content "$app\nsh\app.json" | ConvertFrom-Json).version), and it says: $((Get-Content "$out\9-version.txt" | Select-String 'Lihua 0') -join ' // ')"
Write-Host "the assistant's command still runs: $(!$assistant.HasExited)"
Write-Host "put aside: $((Get-ChildItem $app -Recurse -Force | Where-Object Name -match 'nsh-updater-' | ForEach-Object Name) -join ', ')"
$assistant.Kill(); Start-Sleep 1
Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -match 'Lihua' | Format-List DisplayName, DisplayVersion, Publisher
App | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
App | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 5
Write-Host "still runs after its windows were closed: $([bool](App))"
App | Stop-Process
# The next start clears away what was in use.
Start-Process "$app\Lihua.exe"; Start-Sleep 40
Write-Host "still put aside after the next start: $((Get-ChildItem $app -Recurse -Force | Where-Object Name -match 'nsh-updater-' | ForEach-Object Name) -join ', ')"
App | Stop-Process; Start-Sleep 1
Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -Wait; Start-Sleep 3
Write-Host "left after uninstalling: $((Get-ChildItem $app -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object FullName) -join ', ')"
Write-Host "in the start menu: $((Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'Lihua*.lnk' | ForEach-Object Name) -join ', ')"
Write-Host "on the path: $([Environment]::GetEnvironmentVariable('Path', 'User'))"
$server | Stop-Process
