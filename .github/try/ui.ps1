# Sees and presses what the app shows.
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
# GitHub's machines begin with a screen of 1024x768. The largest that they can have is taken.
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Display {
  [StructLayout(LayoutKind.Sequential)] struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device; public short Spec, Driver, Size, Extra; public int Fields;
    public int X, Y, Orientation, Fixed; public short Color, Duplex, YResolution, TrueType, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public short LogPixels;
    public int Bits, Width, Height, Flags, Frequency, IcmMethod, IcmIntent, Media, Dither, Reserved1, Reserved2, PanningWidth, PanningHeight;
  }
  [DllImport("user32.dll")] static extern bool EnumDisplaySettings(string device, int which, ref Mode mode);
  [DllImport("user32.dll")] static extern int ChangeDisplaySettings(ref Mode mode, int flags);
  public static string Largest(int width, int height) {
    var best = new Mode(); var mode = new Mode(); mode.Size = (short)Marshal.SizeOf(typeof(Mode)); var all = "";
    for (int i = 0; EnumDisplaySettings(null, i, ref mode); i++) {
      if (!all.Contains(" " + mode.Width + "x" + mode.Height)) all += " " + mode.Width + "x" + mode.Height;
      if (mode.Width <= width && mode.Height <= height && mode.Width * mode.Height >= best.Width * best.Height) best = mode;
    }
    return best.Width + "x" + best.Height + " (" + ChangeDisplaySettings(ref best, 0) + ") of" + all;
  }
}
'@
Write-Host "screen: $([Display]::Largest(1920, 1200))"
$A = [Windows.Automation.AutomationElement]
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$out\$name.png")
}
# The app, and not the command, which has the same name.
function App() { Get-Process Lihua -ErrorAction SilentlyContinue | Where-Object Path -notmatch '\\bin\\' }
function Windows() {
  $id = (App | Select-Object -First 1).Id
  if (!$id) { return @() }
  $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, (New-Object Windows.Automation.PropertyCondition ($A::ProcessIdProperty, $id)))
}
function Find($name) {
  foreach ($w in Windows) {
    $one = $w.FindFirst([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition ($A::NameProperty, $name)))
    if ($one) { return $one }
  }
  # Or what begins so, as the letters of a list do.
  foreach ($w in Windows) {
    foreach ($one in $w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
      if ($name.Length -gt 12 -and $one.Current.Name.StartsWith($name)) { return $one }
    }
  }
}
function Wait($name, $seconds = 20) {
  for ($i = 0; $i -lt $seconds * 2; $i++) { $one = Find $name; if ($one) { return $one }; Start-Sleep -Milliseconds 500 }
  Write-Host "::warning::nothing is called '$name'"
}
function Press($name) {
  $one = Wait $name
  if (!$one) { return }
  # The words on a button can have the name of what is wanted, as "None" has while its menu is yet to open.
  for ($i = 0; $i -lt 20; $i++) {
    $same = foreach ($w in Windows) { $w.FindAll([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition ($A::NameProperty, $one.Current.Name))) }
    foreach ($each in $same) {
      $p = $null
      if ($each.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return }
      if ($each.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select(); return }
    }
    Start-Sleep -Milliseconds 500
  }
  Write-Host "::warning::'$name' cannot be pressed: $(($one.GetSupportedPatterns() | ForEach-Object ProgrammaticName) -join ', ')"
}
function Names($file) {
  $all = foreach ($w in Windows) { "== $($w.Current.Name)"; $w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType.','') | $($_.Current.Name)" } }
  $all | Out-File "$out\$file.txt" -Encoding utf8
}

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Mouse {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  // What a precision touchpad sends: small steps sideways, and more of them after the fingers have left.
  public static void Flick(int step, int times) {
    for (int i = 0; i < times; i++) { mouse_event(0x1000, 0, 0, step, UIntPtr.Zero); System.Threading.Thread.Sleep(10); }
  }
}
'@
