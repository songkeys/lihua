# How soon the first letter that is a page is there on Windows, when Lihua is opened for the first time and again, and
# what the programs for pages take. BUNDLE names another interface that lies beside this file.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
function Color($x, $y) {
  $dot = New-Object System.Drawing.Bitmap 1, 1
  $g = [System.Drawing.Graphics]::FromImage($dot); $g.CopyFromScreen($x, $y, 0, 0, $dot.Size); $g.Dispose()
  $c = $dot.GetPixel(0, 0); $dot.Dispose(); '{0:x2}{1:x2}{2:x2}' -f $c.R, $c.G, $c.B
}
function Programs($when) {
  $ours = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -match 'lihua'
  $own = 0; foreach ($one in $ours) { $own += (Get-Process -Id $one.ProcessId -ErrorAction SilentlyContinue).PrivateMemorySize64 }
  Write-Host "$when`: $(@($ours).Count) programs for pages of ours, $([int]($own / 1MB)) MB of their own; Lihua $([int]((App | Select-Object -First 1).PrivateMemorySize64 / 1MB)) MB"
}
function First($when) {
  Keys '^f'; Keys '^a'; Keys 'Paper & Ink'; Start-Sleep 2; $row = Row 'Paper & Ink, The winter paper'; if (!$row) { Shot "$when-none"; return }
  $was = Color 500 400; $clock = [Diagnostics.Stopwatch]::StartNew(); On $row
  while ($clock.ElapsedMilliseconds -lt 15000) { if ((Color 500 400) -eq 'efe5d4') { break }; Start-Sleep -Milliseconds 15 }
  Write-Host "$when`: the first page is there $($clock.ElapsedMilliseconds) ms after the press ($was before)"
}
function Begin($when) {
  $clock = [Diagnostics.Stopwatch]::StartNew(); explorer.exe "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Lihua.lnk"
  while ($clock.ElapsedMilliseconds -lt 60000 -and !@(Windows).Count) { Start-Sleep -Milliseconds 50 }
  Write-Host "$when`: a window after $($clock.ElapsedMilliseconds) ms"
}

Privacy
Start-Process "$got\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Copy-Item "$PSScriptRoot\$env:BUNDLE.nshc" "$env:LOCALAPPDATA\Programs\Lihua\nsh\bundle.nshc" -Force; Write-Host "with the interface $env:BUNDLE"
Begin 'installed'; Press 'Try with Sample Emails'; Start-Sleep 8; Programs 'before a page'; First 'at first'; Start-Sleep 2; Programs 'after a page'; Shot 's1'
foreach ($i in 1, 2) {
  App | Stop-Process; Start-Sleep 4; Begin "opened again ($i)"; Start-Sleep 5; Programs 'before a page'; First "again ($i)"; Start-Sleep 2; Programs 'after a page'; Shot "s2-$i"
}
App | Stop-Process
