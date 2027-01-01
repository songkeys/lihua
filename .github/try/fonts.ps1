# From which fonts Windows takes Chinese characters: with Lihua's words in each way to say "Chinese", and in English over
# the same Chinese letters. A language is kept as the settings keep it.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
$kept = "$env:APPDATA\io.github.songkeys.lihua"
Privacy
Write-Host "languages: $((Get-WinUserLanguageList).LanguageTag -join ', '), formats: $((Get-ItemProperty 'HKCU:\Control Panel\International').LocaleName)"
Add-Type -AssemblyName System.Drawing
Write-Host "fonts: $(((New-Object System.Drawing.Text.InstalledFontCollection).Families.Name | Where-Object { $_ -match 'YaHei|Gothic|Meiryo|JhengHei|SimSun|DengXian|Malgun|Mincho|KaiTi|FangSong|Sitka' }) -join ', ')"
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
$with = "$PSScriptRoot\$($env:BUNDLE).nshc"; if (Test-Path $with) { Copy-Item $with "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
function Speaks($tag) {
  App | Stop-Process; Start-Sleep 2
  New-Item -ItemType Directory -Force $kept | Out-Null; Remove-Item "$kept\storage*" -Force -ErrorAction SilentlyContinue
  [IO.File]::WriteAllText("$kept\storage.json", (@{ language = $tag; letterKeys = 'yes' } | ConvertTo-Json -Compress))
  explorer.exe $link; Start-Sleep 9
}
Speaks 'zh'; Shot 'f-zh-greeting'; Press '先用示例邮件试试'; Start-Sleep 5
foreach ($tag in 'zh', 'zh-CN', 'zh-Hans', 'en') {
  Speaks $tag
  foreach ($one in '林梅', '小姨', '周扬') { $row = Row $one; if ($row) { On $row; Start-Sleep 3; Shot "f-$tag-$one" } }
  Keys '^r'; Start-Sleep 2; Set-Clipboard '好的，周六见。直接去海边，还是先吃饺子？'; Keys '^v'; Start-Sleep 2; Shot "f-$tag-answer"; Keys '{ESC}'; Start-Sleep 1
}
App | Stop-Process
