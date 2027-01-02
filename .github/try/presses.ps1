# Where its buttons are on a screen of 1920 x 1080, from the right and from below. Three with a long name take two lines.
$eleven = (Get-CimInstance Win32_OperatingSystem).Caption -match 'Windows 11'
Write-Host "== done ($((Get-CimInstance Win32_OperatingSystem).Caption), $($b.Width) x $($b.Height))"
Work; Start-Sleep 2
Told friend 'Shall we walk or row?' '1-done' 84 -102
Write-Host '== somebody new is let in'
Told stranger 'A question about your talk' '2-welcome' 283 -93
Write-Host '== a code'
Set-Clipboard 'nothing'
# Windows 11 has a button of its own below.
Told code 'Your sign-in code' '3-copy' 198 $(if ($eleven) { -149 } else { -93 })
Write-Host "copied: $(Get-Clipboard)"
Write-Host '== a company'
Told machine 'A third-party app was added' '4-machine' 198 -93
Write-Host '== an invitation'
Told invitation 'Plans for spring' '5-accept' 312 -93
python $mail wait 'Accepted: Plans for spring' Sent | Select-Object -First 3
Write-Host '== an answer of one''s own'
Told friend 'Which boat?' '6-reply' 198 -102
Keys 'The green one.'; Start-Sleep 1; Shot '6-replied'; Keys '{ESC}'; Start-Sleep 1
Write-Host '== an assistant'
Told friend 'Who rows?' '7-ask' 312 -102
Write-Host "it got: $(Get-Content "$PSScriptRoot\asked.txt" -ErrorAction SilentlyContinue)"
Write-Host '== with no window of Lihua'
# It says first that it still runs, and Windows shows one after the other.
CloseMain; Start-Sleep 14
Told friend 'The last ferry' '8-tray' 84 -102
Write-Host '== with Lihua closed'
Work; python $post friend 'Left on the quay'; Start-Sleep 4; Get-Process Lihua | Stop-Process -Force; Start-Sleep 1; Shot '9-closed'
Write-Host "running: $((Get-Process Lihua -ErrorAction SilentlyContinue).Count), the letter is $(Of 'Left on the quay')"
At 84 -102; Start-Sleep 12; Shot '9-closed-pressed'
Write-Host "running: $((Get-Process Lihua -ErrorAction SilentlyContinue).Count), in front $(Front), the letter is $(Of 'Left on the quay')"
