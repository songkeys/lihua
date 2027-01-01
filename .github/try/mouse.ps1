# A real mouse and real keys, and the windows and letters that they are for.
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Hand {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int width, int height, bool draw);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, UIntPtr first, string second, uint flags, uint wait, out UIntPtr answer);
  static void At(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(300); }
  public static void Right(int x, int y) { At(x, y); mouse_event(8, 0, 0, 0, UIntPtr.Zero); mouse_event(16, 0, 0, 0, UIntPtr.Zero); }
  public static void Wheel(int x, int y, int notches) {
    At(x, y);
    for (int i = 0; i < Math.Abs(notches); i++) { mouse_event(0x0800, 0, 0, Math.Sign(notches) * 120, UIntPtr.Zero); System.Threading.Thread.Sleep(60); }
  }
  public static void Drag(int x, int from, int to) {
    At(x, from); mouse_event(2, 0, 0, 0, UIntPtr.Zero);
    for (int i = 1; i <= 20; i++) { SetCursorPos(x, from + (to - from) * i / 20); System.Threading.Thread.Sleep(20); }
    mouse_event(4, 0, 0, 0, UIntPtr.Zero);
  }
  /// Every program is told that the look of the system is another.
  public static void Themes() { UIntPtr answer; SendMessageTimeout((IntPtr)0xffff, 0x001A, UIntPtr.Zero, "ImmersiveColorSet", 2, 2000, out answer); }
  public static void Click(int x, int y, int times) {
    SetCursorPos(x, y); System.Threading.Thread.Sleep(300);
    for (int i = 0; i < times; i++) {
      mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(30);
      mouse_event(4, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(90);
    }
  }
}
'@
$All = [Windows.Automation.Condition]::TrueCondition
$Tree = [Windows.Automation.TreeScope]
function Keys($keys) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 700 }
function On($one, $times = 1) {
  $b = $one.Current.BoundingRectangle
  [Hand]::Click([int]($b.X + $b.Width / 2), [int]($b.Y + $b.Height / 2), $times)
}
function Click($name, $times = 1) { $one = Wait $name; if ($one) { On $one $times; Start-Sleep 3 } }
# Every window with where it lies, and a star at the one in front.
function Say($when) {
  $front = [Hand]::GetForegroundWindow()
  $all = foreach ($w in Windows) {
    $b = $w.Current.BoundingRectangle
    "$(if ([IntPtr]$w.Current.NativeWindowHandle -eq $front) { '*' })$($w.Current.Name) [$([int]$b.X),$([int]$b.Y) $([int]$b.Width)x$([int]$b.Height)]"
  }
  Write-Host "$when`: $($all -join '  |  ')"
}
function Its($title) { Windows | Where-Object { $_.Current.Name.StartsWith($title) } | Select-Object -First 1 }
function Size($title, $width, $height) {
  $w = Its $title; if (!$w) { Write-Host "::warning::no window is called '$title'"; return }
  $b = $w.Current.BoundingRectangle
  [Hand]::MoveWindow([IntPtr]$w.Current.NativeWindowHandle, [int]$b.X, [int]$b.Y, $width, $height, $true) | Out-Null
  Start-Sleep 3
}
# One thing in one window, by what it is and how its name begins.
function In($title, $kind, $name) {
  $w = Its $title; if (!$w) { Write-Host "::warning::no window is called '$title'"; return }
  $one = $w.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq "ControlType.$kind" -and $_.Current.Name.StartsWith($name) } | Select-Object -First 1
  if (!$one) { Write-Host "::warning::no $kind in '$title' is called '$name'" }
  $one
}
# The letter of the list, not what the search offers beside it.
function Row($what) {
  foreach ($w in Windows) {
    $one = $w.FindAll($Tree::Descendants, $All) | Where-Object { $_.Current.Name -match "^(Unread, |\u672a\u8bfb\uff0c)?$([regex]::Escape($what))" } | Select-Object -First 1
    if ($one) { return $one }
  }
  Write-Host "::warning::no letter is called '$what'"
}
# The first start of Windows asks about privacy, over everything else. Then it opens the start menu.
function Privacy() {
  for ($i = 0; $i -lt 8; $i++) {
    $page = $A::RootElement.FindAll($Tree::Children, $All) | Where-Object { $_.Current.ClassName -eq 'Shell_OOBEProxy' } | Select-Object -First 1
    if (!$page) { break }
    if (!$i) { Write-Host "Windows asks something: $($page.Current.Name)" }
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    # Its button for going on, which has no name for others: its card is as large as the screen, or lies in the middle.
    $x, $y = $(if ($b.Width -gt 1100) { 0.755, 0.794 } else { 0.847, 0.855 })
    [Hand]::Click([int]($b.Width * $x), [int]($b.Height * $y), 1); Start-Sleep 2
  }
  Start-Sleep 3; Keys '{ESC}'; Start-Sleep 1
}
