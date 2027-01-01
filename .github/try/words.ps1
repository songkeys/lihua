# What one does with a letter that is shown in words, on Windows, with a real mouse: its photo looked at and asked for its
# menu, words picked, copied and asked for theirs, the menu of the letter, the pictures and files that came along.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
function Search($words) { Keys '^f'; Keys '^a'; Keys $words; Start-Sleep 2 }
function Box($one) { $b = $one.Current.BoundingRectangle; "$([int]$b.X),$([int]$b.Y) $([int]$b.Width)x$([int]$b.Height)" }

Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Press 'Try with Sample Emails'; Start-Sleep 5; Say 'at first'

On (Row 'Zhou Yang, The tabby downstairs'); Start-Sleep 2; Shot 'w1-letter'; Names 'w1-letter'
$photo = Wait 'A tabby cat on a wall' 5
if ($photo) {
  Write-Host "the photo: $(Box $photo)"
  On $photo; Start-Sleep 2; Shot 'w2-viewer'; Names 'w2-viewer'; Keys '{ESC}'; Start-Sleep 1; Shot 'w2-after'
  $b = $photo.Current.BoundingRectangle; $x = [int]($b.X + $b.Width / 2); $y = [int]($b.Y + $b.Height / 2)
  [Hand]::Right($x, $y); Start-Sleep 1; Shot 'w3-photo-menu'; Keys '{ESC}'; Start-Sleep 1
}
# A word of the first line, which begins at the same place in every letter.
Set-Clipboard 'nothing yet'; [Hand]::Click(560, 190, 2); Start-Sleep 1; Shot 'w4-picked'; Keys '^c'; Write-Host "copied: $(Get-Clipboard)"
[Hand]::Right(560, 190); Start-Sleep 1; Shot 'w5-words-menu'; Keys '{ESC}'; Start-Sleep 1

On (Row 'Mei Lin, Harbour Museum'); Start-Sleep 2; Shot 'w6-files'; Names 'w6-files'
foreach ($one in 'The two signs side by side', 'Harbour signs, both options.pdf') {
  $file = Wait $one 3; if (!$file) { continue }
  Write-Host "$one`: $(Box $file)"; On $file; Start-Sleep 4; Shot "w7-$(($one -split ' ')[1])"; Say "after a press on $one"
  if ($one -like '*side') { Keys '{ESC}'; Start-Sleep 1 }
}
App | Stop-Process
