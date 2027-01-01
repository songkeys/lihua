# Letters in windows of their own, on Windows: opened by a double click of the mouse and by Ctrl+O, answered, made as
# small as they go, with a page that is wider than that, and closed again. And how long a page takes to be seen.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
# Whether the words of a page are there, and how many programs for pages run.
function Page($when, $words) {
  $seen = foreach ($w in Windows) { if ($w.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.Name -match $words } | Select-Object -First 1) { $w.Current.Name } }
  Write-Host "$when`: '$words' is told in [$($seen -join ', ')], $(@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count) programs for pages"
}
function Watch($name, $words) {
  $from = Get-Date
  foreach ($at in 0.3, 1, 3, 6) {
    $left = $at - ((Get-Date) - $from).TotalSeconds; if ($left -gt 0) { Start-Sleep -Milliseconds ([int]($left * 1000)) }
    Shot "$name-$at"; Page "$name after $([math]::Round(((Get-Date) - $from).TotalSeconds, 1)) s" $words
  }
}

Write-Host "== $((Get-CimInstance Win32_OperatingSystem).Caption) $env:PROCESSOR_ARCHITECTURE, screen $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
Privacy; Shot 'a0-start'

Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
# Another interface in the same package, to try a change without making all of it anew (`nsh build --release -o`).
if (Test-Path "$PSScriptRoot\bundle.nshc") { Copy-Item "$PSScriptRoot\bundle.nshc" "$env:LOCALAPPDATA\Programs\Lihua\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
Press 'Try with Sample Emails'; Start-Sleep 5; Say 'at first'

Write-Host '== a double click'
Click 'Unread, Leslie Grant, Table manners' 2; Say 'after a double click'; Shot 'a1-double'
Click 'Write back to Leslie Grant'; Keys 'Soup comes first, of course.'; Start-Sleep 1; Shot 'a2-answer'; Say 'while it is answered'; Names 'a2-answer'
Keys '{ESC}'; Start-Sleep 1; Shot 'a3-kept'; Keys '{ESC}'; Start-Sleep 1; Say 'after Escape twice'; Shot 'a4-closed'

Write-Host '== Ctrl+O, Ctrl+E and Ctrl+W'
Click 'Unread, Mei Lin, Harbour Museum'; Keys '^o'; Start-Sleep 3; Say 'after Ctrl+O'; Shot 'a5-ctrl-o'
Keys '^w'; Start-Sleep 1; Say 'after Ctrl+W'
Keys '^o'; Start-Sleep 3; Keys '^e'; Start-Sleep 2; Say 'after Ctrl+O and Ctrl+E'; Shot 'a6-done'; Names 'a6-done'
Press 'Undo'; Start-Sleep 3; Say 'after Undo'; Shot 'a7-undone'; if (Its 'Harbour Museum') { Keys '^w' }

Write-Host '== pages'
foreach ($one in @('margin', 'The Sunday Margin, Nobody writes', 'Nobody writes', 'eleven letters'), @('ink', 'Paper & Ink, The winter paper', 'The winter paper', 'Every order until Sunday')) {
  $name, $what, $title, $words = $one
  Keys '^f'; Keys '^a'; Keys ($what -split ',')[0]; Start-Sleep 3
  $row = Row $what; if (!$row) { Shot "p-$name"; Names "p-$name"; Keys '{ESC}'; continue }
  Write-Host "its row: $($row.Current.Name)"
  On $row; Watch "p-$name-main" $words
  On (Row $what) 2; Watch "p-$name-window" $words; Say 'its window'; Names "p-$name"
  Size $title 640 700; Shot "p-$name-640"; Size $title 200 200; Say 'as small as it goes'; Shot "p-$name-least"
  if (Its $title) { (Its $title).SetFocus(); Keys '^w'; Say 'closed' }
}
App | Stop-Process
