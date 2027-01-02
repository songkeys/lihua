# What a hand does: fields, keys, clicks.
$Tree = [Windows.Automation.TreeScope]
function Is($property, $value) { New-Object Windows.Automation.PropertyCondition ($property, $value) }
function Field($name) {
  $what = New-Object Windows.Automation.AndCondition (Is $A::NameProperty $name), (Is $A::ControlTypeProperty ([Windows.Automation.ControlType]::Edit))
  for ($i = 0; $i -lt 20; $i++) {
    foreach ($w in Windows) { $one = $w.FindFirst($Tree::Descendants, $what); if ($one) { return $one } }
    Start-Sleep -Milliseconds 500
  }
  Write-Host "::warning::no field is called '$name'"
}
function Keys($text) { [System.Windows.Forms.SendKeys]::SendWait($text) }
function Fill($name, $text) {
  $one = Field $name; if (!$one) { return }
  try { $one.SetFocus() } catch { Write-Host "::warning::'$name' takes no focus: $_" }
  Start-Sleep -Milliseconds 400; Keys '^a'; Keys $text; Start-Sleep -Milliseconds 400
}
function Open($name) {
  $one = Wait $name; if (!$one) { return }
  $p = $null
  if ($one.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { $p.Expand() } else { Press $name }
  Start-Sleep 1
}
function CloseMain() {
  foreach ($w in Windows) { $p = $null; if ($w.Current.Name -like 'Lihua*' -and $w.TryGetCurrentPattern([Windows.Automation.WindowPattern]::Pattern, [ref]$p)) { $p.Close() } }
}
function Click($one, [switch]$second) {
  $r = $one.Current.BoundingRectangle
  [Mouse]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 300
  if ($second) { [Mouse]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); [Mouse]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero) }
  else { [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
}
# The first start of Windows 11 asks about privacy, over everything else. Then it opens the start menu by itself, which
# takes the keys.
function Ready() {
  for ($i = 0; $i -lt 8 -and $A::RootElement.FindFirst($Tree::Children, (Is $A::ClassNameProperty 'Shell_OOBEProxy')); $i++) {
    if (!$i) { Write-Host 'Windows asks something first' }
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    # Its button, where Windows had it until the end of 2026, and where it has it since.
    foreach ($at in @(0.847, 0.855), @(0.7516, 0.786)) {
      [Mouse]::SetCursorPos([int]($b.Width * $at[0]), [int]($b.Height * $at[1])) | Out-Null; Start-Sleep -Milliseconds 200
      [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2
    }
  }
  Start-Sleep 3; Keys '{ESC}'; Start-Sleep 1
}
