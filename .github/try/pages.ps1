# What one does with a letter that is shown as a page, on Windows: how soon it is there, turned with the wheel, its
# pictures and links pressed with both buttons, words picked and copied, the keys after that, marks, the dark, larger.
# The screen is 1920x1080 and the window lies where it opens at first, so places are said in pixels.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
function Color($x, $y) {
  $dot = New-Object System.Drawing.Bitmap 1, 1
  $g = [System.Drawing.Graphics]::FromImage($dot); $g.CopyFromScreen($x, $y, 0, 0, $dot.Size); $g.Dispose()
  $c = $dot.GetPixel(0, 0); $dot.Dispose(); '{0:x2}{1:x2}{2:x2}' -f $c.R, $c.G, $c.B
}
# How long it takes until that place has another color than now, and stays so.
function Until($what, $x, $y, $act, $most = 12000) {
  $was = Color $x $y; $clock = [Diagnostics.Stopwatch]::StartNew(); & $act
  while ($clock.ElapsedMilliseconds -lt $most) { $now = Color $x $y; if ($now -ne $was -and $now -ne 'ffffff') { break }; Start-Sleep -Milliseconds 15 }
  Write-Host "$what`: $was, then $now after $($clock.ElapsedMilliseconds) ms, $(@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count) programs for pages"
}
function Search($words) { Keys '^f'; Keys '^a'; Keys $words; Start-Sleep 2 }

Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
$app = "$env:LOCALAPPDATA\Programs\Lihua"
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Press 'Try with Sample Emails'; Start-Sleep 5; Say 'at first'

Search 'Paper & Ink'; $row = Row 'Paper & Ink, The winter paper'
Until 'the first page' 500 400 { On $row }; Start-Sleep 1; Shot 'q1-first'
[Hand]::Wheel(848, 600, -3); Start-Sleep 1; Shot 'q2-wheel'; [Hand]::Wheel(848, 600, 6); Start-Sleep 1
[Hand]::Click(848, 380, 1); Start-Sleep 2; Shot 'q3-viewer'; Say 'a press on a picture'; Keys '{ESC}'; Start-Sleep 1
[Hand]::Right(848, 380); Start-Sleep 1; Shot 'q4-picture-menu'; Keys '{ESC}'
[Hand]::Right(848, 746); Start-Sleep 1; Shot 'q5-link-menu'; Keys '{ESC}'
Set-Clipboard 'nothing yet'; [Hand]::Click(677, 657, 2); Start-Sleep 1; Shot 'q6-picked'; Keys '^c'; Write-Host "copied: $(Get-Clipboard)"
[Hand]::Click(500, 600, 1); Start-Sleep 1; Keys '{DOWN}'; Start-Sleep 2; Shot 'q7-next'; Keys '{UP}'; Start-Sleep 2; Shot 'q7-back'
Press '1 in This Email'; Start-Sleep 2; Shot 'q8-marks'; Keys '{ESC}'; Start-Sleep 1; Shot 'q8-after'
[Hand]::Click(848, 746, 1); Start-Sleep 6; Shot 'q9-link'
$A::RootElement.FindAll($Tree::Children, $All) | ForEach-Object { "  $($_.Current.ClassName) | $($_.Current.Name)" } | Write-Host
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2

Write-Host '== one after the other'
foreach ($one in 'The Sunday Margin, Nobody writes', 'Rail Tickets, Booked', 'Corner Bakery, Your receipt', 'Forge, ', 'Harbour Bank, Your November', 'Nils Berg, ') {
  Search ($one -split ',')[0]; $row = Row $one; if (!$row) { continue }
  Until $one 500 400 { On $row } 2500; Start-Sleep 1; Shot "q10-$(($one -split '[ ,]')[0])"
}
Write-Host '== larger, and answered over a page'
Search 'Paper & Ink'; On (Row 'Paper & Ink, The winter paper'); Start-Sleep 2
$p = $null; $w = Its 'Lihua'; if ($w.TryGetCurrentPattern([Windows.Automation.WindowPattern]::Pattern, [ref]$p)) { $p.SetWindowVisualState('Maximized'); Start-Sleep 2; Shot 'q11-largest'; $p.SetWindowVisualState('Normal'); Start-Sleep 2 }
Shot 'q11-again'; Keys '^r'; Start-Sleep 2; Shot 'q12-answer'
foreach ($by in -220, 330) {
  $edge = Wait 'Edge between the email and the reply' 5; if (!$edge) { break }
  $b = $edge.Current.BoundingRectangle; $y = [int]($b.Y + $b.Height / 2)
  [Hand]::Drag([int]($b.X + $b.Width / 2), $y, $y + $by); Start-Sleep 1
  Shot "q12-edge$by"; Write-Host "the edge was at $y, and is at $([int](Wait 'Edge between the email and the reply' 5).Current.BoundingRectangle.Y) after $by"
}
Keys '{ESC}'; Start-Sleep 1

Write-Host '== in the dark'
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme 0 -Type DWord
[Hand]::Themes(); Start-Sleep 3; Shot 'q13-dark'
Search 'The Sunday Margin'; On (Row 'The Sunday Margin, Nobody writes'); Start-Sleep 3; Shot 'q14-dark'
Search 'Corner Bakery'; On (Row 'Corner Bakery, Your receipt'); Start-Sleep 3; Shot 'q15-dark'
App | Stop-Process
