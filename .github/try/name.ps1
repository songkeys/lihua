# Lihua for somebody whose name on Windows is Chinese, so every one of its folders is called that way: installed,
# opened and gone through as that user, with pictures, pages, files and the command.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Privacy
$name = '李华 张'; $place = "C:\Users\$name"
$word = ConvertTo-SecureString "Try-$([guid]::NewGuid())" -AsPlainText -Force
New-LocalUser -Name $name -Password $word | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $name
$who = New-Object System.Management.Automation.PSCredential ("$env:COMPUTERNAME\$name", $word)
New-Item -ItemType Directory -Force C:\try | Out-Null
Copy-Item "$got\Lihua-setup.exe" C:\try; Copy-Item "$PSScriptRoot\bundle.nshc" C:\try -ErrorAction SilentlyContinue
icacls C:\try /grant '*S-1-5-32-545:(OI)(CI)M' /T | Out-Null
# What a script says comes back in a file, for the other user has a console of their own.
function As($script) {
  $n = [guid]::NewGuid().ToString('N').Substring(0, 6)
  # Windows gives the new program the folders of whoever starts it.
  $folders = "`$env:USERPROFILE = '$place'; `$env:APPDATA = '$place\AppData\Roaming'; `$env:LOCALAPPDATA = '$place\AppData\Local'; `$env:TEMP = `$env:TMP = '$place\AppData\Local\Temp'"
  "$folders`n& { $script } *>&1 | Out-File C:\try\$n.txt -Encoding utf8`n'end' | Out-File C:\try\$n.end" | Out-File "C:\try\$n.ps1" -Encoding utf8BOM
  Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "C:\try\$n.ps1" -Credential $who -LoadUserProfile -WorkingDirectory C:\try
  for ($i = 0; $i -lt 180 -and !(Test-Path "C:\try\$n.end"); $i++) { Start-Sleep 1 }
  Get-Content "C:\try\$n.txt" -Encoding utf8 -ErrorAction SilentlyContinue | Write-Host
}
As "whoami; [Environment]::GetFolderPath('LocalApplicationData'); Get-ChildItem `$env:TEMP -ErrorAction SilentlyContinue | Measure-Object | ForEach-Object Count"
As "Start-Process C:\try\Lihua-setup.exe -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait; Get-ChildItem `"`$env:LOCALAPPDATA\Programs\Lihua`" | ForEach-Object FullName"
$app = "$place\AppData\Local\Programs\Lihua"
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
As "Start-Process `"`$env:LOCALAPPDATA\Programs\Lihua\Lihua.exe`"; Start-Sleep 8; Get-Process Lihua | ForEach-Object Path"
Start-Sleep 4; Shot 'n1-greeting'; Say 'at first'
Press 'Try with Sample Emails'; Start-Sleep 5; Shot 'n2-inbox'
On (Row 'Mei Lin, Harbour Museum'); Start-Sleep 3; Shot 'n3-picture'; Names 'n3-picture'
On (Row 'Zhou Yang, The tabby'); Start-Sleep 3; Shot 'n4-photo'; $photo = Wait 'A tabby cat on a wall' 5; if ($photo) { On $photo }; Start-Sleep 2; Shot 'n5-viewer'; Keys '{ESC}'; Start-Sleep 1
Keys '^f'; Keys 'Paper & Ink'; Start-Sleep 2; On (Row 'Paper & Ink, The winter paper'); Start-Sleep 5; Shot 'n6-page'; Keys '{ESC}'; Start-Sleep 1
Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Select-Object -First 1 | ForEach-Object { [regex]::Match($_.CommandLine, '--user-data-dir="[^"]*"').Value } | Write-Host
On (Row 'Mei Lin, Harbour Museum'); Start-Sleep 3
Press 'Harbour signs, both options.pdf'; Start-Sleep 8; Shot 'n7-file'; Say 'a file was opened'
$A::RootElement.FindAll($Tree::Children, $All) | ForEach-Object { "  $($_.Current.ClassName) | $($_.Current.Name)" } | Write-Host
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2
$p = $null; (Its 'Lihua').SetFocus(); Keys '^,'; Start-Sleep 4; On (In 'Settings' 'TabItem' 'AI assistants'); Start-Sleep 3; Shot 'n8-assistants'; Names 'n8-assistants'; Press 'Install'; Start-Sleep 5; Shot 'n9-installed'
As "`$p = [Environment]::GetEnvironmentVariable('Path', 'User'); `"path: `$p`"; `$env:Path += `";`$p`"; (Get-Command lihua -ErrorAction SilentlyContinue).Source; lihua --version; lihua status; lihua --demo list | Select-Object -First 4; `$id = (lihua --demo list --json | ConvertFrom-Json | Where-Object { `$_.subject -match 'tabby' }).id; lihua --demo show `$id --json | Select-String '\`"path\`"' | Select-Object -First 1"
As "Get-ChildItem `$env:APPDATA, `$env:LOCALAPPDATA -Directory -Recurse -Depth 1 -ErrorAction SilentlyContinue | Where-Object FullName -match 'ihua' | ForEach-Object FullName; Get-ChildItem `"`$env:LOCALAPPDATA\Temp`" -Recurse -ErrorAction SilentlyContinue | Where-Object Name -match 'pdf' | ForEach-Object FullName"
App | Stop-Process -Force
