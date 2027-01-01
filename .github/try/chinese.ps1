# Lihua on a Windows in English with the formats of China, as many have it there: words and dates have to be in one
# language. Then in Chinese, which is chosen in Lihua: the system itself would need somebody to sign in anew.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
function Han($file) { Get-Content "$out\$file.txt" -Encoding utf8 | Where-Object { $_ -match '\p{IsCJKUnifiedIdeographs}' } | Select-Object -First 12 }
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Privacy
Set-Culture zh-CN; Set-WinHomeLocation -GeoId 45
Write-Host "languages: $((Get-WinUserLanguageList).LanguageTag -join ', '), formats: $((Get-ItemProperty 'HKCU:\Control Panel\International').LocaleName)"
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }

Write-Host '== words in English, formats of China'
explorer.exe $link; Start-Sleep 10; Shot 'e1-greeting'; Names 'e1-greeting'
Press 'Try with Sample Emails'; Start-Sleep 5; Shot 'e2-inbox'; Names 'e2-inbox'
Press 'Unread, Leslie Grant, Reading group: Lu Xun'; Start-Sleep 3; Shot 'e3-invitation'; Names 'e3-invitation'
foreach ($one in 'e1-greeting', 'e2-inbox', 'e3-invitation') { Write-Host "Chinese in $one`:"; Han $one | Write-Host }

Write-Host '== all in Chinese'
Keys '^,'; Start-Sleep 4; Shot 'e4-settings'; Names 'e4-settings'
On (In 'Settings' 'ComboBox' 'Language'); Start-Sleep 2; Shot 'e5-languages'; Names 'e5-languages'; Click '简体中文'; Start-Sleep 2; Shot 'e6-chosen'
App | Stop-Process; Start-Sleep 3
Get-ChildItem $env:APPDATA, $env:LOCALAPPDATA -Recurse -Filter storage.json -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "$($_.FullName): $(Get-Content $_.FullName -Raw)" }
Remove-Item "$env:APPDATA\Lihua\sample" -Recurse -Force
explorer.exe $link; Start-Sleep 10; Shot 'c1-greeting'; Names 'c1-greeting'
Press '先用示例邮件试试'; Start-Sleep 5; Shot 'c2-inbox'; Names 'c2-inbox'
$n = 0
foreach ($one in '林梅', 'Tom Whitfield', '周扬') { $n++; $row = Row $one; if ($row) { On $row; Start-Sleep 3; Shot "c3-letter$n" } }
Keys '^r'; Start-Sleep 2; Keys '^a'; Set-Clipboard '好的，周六见。我会带上照片。'; Keys '^v'; Start-Sleep 1; Shot 'c4-answer'; Keys '{ESC}'; Start-Sleep 1
Keys '^n'; Start-Sleep 2; Shot 'c5-new'; Keys '{ESC}'; Start-Sleep 1
Keys '^k'; Start-Sleep 2; Shot 'c6-palette'; Keys '{ESC}'; Start-Sleep 1
Keys '^f'; Set-Clipboard '护照'; Keys '^v'; Start-Sleep 2; Shot 'c7-search'; Keys '{ESC}'; Start-Sleep 1
Keys '^,'; Start-Sleep 4; Shot 'c8-settings'; Names 'c8-settings'
App | Stop-Process
