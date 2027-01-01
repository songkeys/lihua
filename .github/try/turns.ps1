# Two versions of Lihua, started in turn on one machine: how soon after a start its window is there, the letters in it,
# and the first letter that is a page. Machines differ by more than versions do, so two runs of soon.ps1 cannot tell.
param([string]$old, [string]$new, [int]$times = 15)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Turn {
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] struct Info { public int Size, Width, Height; public short Planes, Bits; public int Compression, Image, X, Y, Used, Important, One, Two, Three; }
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr window, int what, out int value, int size);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr window);
  [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr window, IntPtr dc);
  [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref Info info, uint usage, out IntPtr bits, IntPtr section, uint offset);
  [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr one);
  [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr to, int x, int y, int width, int height, IntPtr from, int fromX, int fromY, uint how);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr one);
  [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfo(uint what, uint number, string text, uint flags);
  [DllImport("user32.dll")] static extern bool SetSysColors(int count, int[] which, int[] colors);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  /// Nothing but white behind the window, so that whatever is dark belongs to it.
  public static void White() { SystemParametersInfo(20, 0, "", 3); SetSysColors(1, new[] { 1 }, new[] { 0xffffff }); }
  static int[] Look(int x, int y, int width, int height) {
    IntPtr bits, screen = GetDC(IntPtr.Zero), memory = CreateCompatibleDC(screen);
    var info = new Info { Size = 40, Width = width, Height = -height, Planes = 1, Bits = 32 };
    IntPtr map = CreateDIBSection(screen, ref info, 0, out bits, IntPtr.Zero, 0), was = SelectObject(memory, map);
    BitBlt(memory, 0, 0, width, height, screen, x, y, 0x00CC0020);
    var all = new int[width * height]; Marshal.Copy(bits, all, 0, all.Length);
    SelectObject(memory, was); DeleteObject(map); DeleteDC(memory); ReleaseDC(IntPtr.Zero, screen);
    return all;
  }
  /// Milliseconds until its window is there, until something is drawn in it, and until the list has words.
  public static double[] Begin(string exe, string data) {
    var start = new ProcessStartInfo(exe) { UseShellExecute = false }; start.EnvironmentVariables["LIHUA_DATA_DIR"] = data;
    var clock = Stopwatch.StartNew(); var process = Process.Start(start);
    double window = -1, drawn = -1, words = -1; IntPtr found = IntPtr.Zero; Rect at = new Rect();
    while (clock.ElapsedMilliseconds < 30000) {
      if (found == IntPtr.Zero) {
        EnumWindows((one, _) => {
          uint id; Rect rect; int cloaked;
          GetWindowThreadProcessId(one, out id);
          if (id == process.Id && IsWindowVisible(one) && GetWindowRect(one, out rect) && rect.Right - rect.Left > 400) {
            DwmGetWindowAttribute(one, 14, out cloaked, 4);
            if (cloaked == 0) { found = one; at = rect; }
          }
          return found == IntPtr.Zero;
        }, IntPtr.Zero);
        if (found == IntPtr.Zero) { Thread.Sleep(4); continue; }
        window = clock.Elapsed.TotalMilliseconds;
      }
      int dark = 0, other = 0;
      foreach (int one in Look(at.Left + 70, at.Top + 120, 280, 500)) {
        int red = (one >> 16) & 255, green = (one >> 8) & 255, blue = one & 255;
        if (red + green + blue < 300) dark++;
        if (red + green + blue < 755) other++;
      }
      if (drawn < 0 && other > 1000) drawn = clock.Elapsed.TotalMilliseconds;
      if (dark > 2000) { words = clock.Elapsed.TotalMilliseconds; break; }
    }
    return new[] { window, drawn, words };
  }
  /// Milliseconds from letting the button go until that color is at that place.
  public static double Page(int x, int y, int atX, int atY, int color) {
    SetCursorPos(x, y); Thread.Sleep(400); mouse_event(2, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(30); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    var clock = Stopwatch.StartNew();
    while (clock.ElapsedMilliseconds < 8000) { if ((Look(atX, atY, 1, 1)[0] & 0xffffff) == color) return clock.Elapsed.TotalMilliseconds; Thread.Sleep(4); }
    return -1;
  }
}
'@
function Rest() {
  App | Stop-Process -ErrorAction SilentlyContinue
  Get-Process wsl, wslhost, WindowsTerminal, OpenConsole, SearchHost -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep 3
}
function Middle($all) { $all = @($all | Where-Object { $_ -ge 0 } | Sort-Object); if ($all.Count) { [int](($all[[int][math]::Floor(($all.Count - 1) / 2)] + $all[[int][math]::Floor($all.Count / 2)]) / 2) } }

Privacy
[Turn]::White()
foreach ($one in 'old', 'new') {
  Start-Process "$((Get-Variable $one).Value)\Lihua-setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
  Copy-Item "$env:LOCALAPPDATA\Programs\Lihua" "C:\turns\$one" -Recurse
  $env:LIHUA_DATA_DIR = "C:\turns\data-$one"; Start-Process "C:\turns\$one\Lihua.exe"
  Press 'Try with Sample Emails'; Start-Sleep 8; Shot "$one-first"; Rest
}
$seen = @{ old = @(); new = @() }
foreach ($i in 1..$times) {
  foreach ($one in $(if ($i % 2) { 'old', 'new' } else { 'new', 'old' })) {
    $begin = [Turn]::Begin("C:\turns\$one\Lihua.exe", "C:\turns\data-$one"); $page = $null
    if ($i -le 8) {
      Start-Sleep 5; Keys '^f'; Keys '^a'; Keys 'Paper & Ink'; Start-Sleep 2; $row = Row 'Paper & Ink, The winter paper'
      if ($row) { $b = $row.Current.BoundingRectangle; $page = [Turn]::Page([int]($b.X + $b.Width / 2), [int]($b.Y + $b.Height / 2), 500, 400, 0xefe5d4) }
      if ($i -le 2) { Start-Sleep 1; Shot "$one-$i" }
    } else { Start-Sleep 1 }
    $seen[$one] += , @($begin[0], $begin[1], $begin[2], $page)
    Write-Host ("{0} {1,2}: window {2,6:n0}  drawn {3,6:n0}  words {4,6:n0}  page {5,6:n0}" -f $one, $i, $begin[0], $begin[1], $begin[2], $page)
    Rest
  }
}
foreach ($one in 'old', 'new') {
  $all = $seen[$one]
  Write-Host "MIDDLE $one`: window $(Middle ($all | ForEach-Object { $_[0] })), drawn $(Middle ($all | ForEach-Object { $_[1] })), words $(Middle ($all | ForEach-Object { $_[2] })), page $(Middle ($all | ForEach-Object { if ($null -ne $_[3]) { $_[3] } }))"
}
