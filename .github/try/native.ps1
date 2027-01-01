# A line and a box of the system's own, to compare with. Tells which keys come, and what the two hold.
param([string]$log)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.StartPosition = 'Manual'; $f.Location = New-Object System.Drawing.Point 1400, 100; $f.Size = New-Object System.Drawing.Size 480, 360; $f.TopMost = $true; $f.Text = 'Native'
$one = New-Object System.Windows.Forms.TextBox; $one.Location = New-Object System.Drawing.Point 20, 20; $one.Width = 420
$two = New-Object System.Windows.Forms.RichTextBox; $two.Location = New-Object System.Drawing.Point 20, 70; $two.Size = New-Object System.Drawing.Size 420, 220
foreach ($b in $one, $two) { $b.Font = New-Object System.Drawing.Font 'Segoe UI', 16; $f.Controls.Add($b) }
$one.Add_PreviewKeyDown({ param($s, $e) [IO.File]::AppendAllText($log, "one $($e.KeyCode)`r`n") })
$two.Add_PreviewKeyDown({ param($s, $e) [IO.File]::AppendAllText($log, "two $($e.KeyCode)`r`n") })
$t = New-Object System.Windows.Forms.Timer; $t.Interval = 200
$t.Add_Tick({ [IO.File]::WriteAllText("$log.now", "$($one.Text)|$($two.Text -replace "`n", '/')|$(if ($one.Focused) { 'one' } elseif ($two.Focused) { 'two' } else { 'neither' })") })
$t.Start(); $f.Add_Shown({ $f.Activate() })
[System.Windows.Forms.Application]::Run($f)
