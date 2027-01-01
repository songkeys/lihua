# Lihua on a Windows that is in Chinese itself. The language is installed and given to new users, and Lihua runs as one of
# them, for a language only counts from the next sign-in on. The font of the system's own words belongs to the screen, so
# it is set there as a Chinese Windows has it.
param([string]$got)
$out = "$env:RUNNER_TEMP\seen"; New-Item -ItemType Directory -Force $out | Out-Null
. "$PSScriptRoot\ui.ps1"
. "$PSScriptRoot\mouse.ps1"
Privacy
$t = Get-Date; Install-Language zh-CN | Out-String | Write-Host; Write-Host "the language took $([int]((Get-Date) - $t).TotalSeconds) s"
Set-WinUserLanguageList zh-CN -Force; Set-WinUILanguageOverride -Language zh-CN; Set-Culture zh-CN; Set-WinHomeLocation -GeoId 45
Set-SystemPreferredUILanguage zh-CN; Copy-UserInternationalSettingsToSystem -WelcomeScreen $true -NewUser $true
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Letters {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Font {
    public int Height, Width, Escapement, Orientation, Weight; public byte Italic, Underline, StrikeOut, Set, OutPrecision, ClipPrecision, Quality, PitchAndFamily;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Face;
  }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Metrics {
    public int Size, BorderWidth, ScrollWidth, ScrollHeight, CaptionWidth, CaptionHeight; public Font Caption; public int SmallCaptionWidth, SmallCaptionHeight; public Font SmallCaption;
    public int MenuWidth, MenuHeight; public Font Menu, Status, Message; public int PaddedBorder;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfo(uint action, uint size, ref Metrics metrics, uint how);
  public static string Say(string face) {
    var m = new Metrics(); m.Size = Marshal.SizeOf(typeof(Metrics)); SystemParametersInfo(0x29, (uint)m.Size, ref m, 0); var before = m.Message.Face;
    m.Caption.Face = m.SmallCaption.Face = m.Menu.Face = m.Status.Face = m.Message.Face = face; SystemParametersInfo(0x2A, (uint)m.Size, ref m, 3);
    SystemParametersInfo(0x29, (uint)m.Size, ref m, 0); return before + " -> " + m.Message.Face;
  }
}
'@
Write-Host "the system's font: $([Letters]::Say('Microsoft YaHei UI'))"
$name = '张李华'; $place = "C:\Users\$name"
$word = ConvertTo-SecureString "Try-$([guid]::NewGuid())" -AsPlainText -Force
New-LocalUser -Name $name -Password $word | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $name
$who = New-Object System.Management.Automation.PSCredential ("$env:COMPUTERNAME\$name", $word)
New-Item -ItemType Directory -Force C:\try | Out-Null; Copy-Item "$got\Lihua-setup.exe" C:\try; icacls C:\try /grant '*S-1-5-32-545:(OI)(CI)M' /T | Out-Null
function As($script) {
  $n = [guid]::NewGuid().ToString('N').Substring(0, 6)
  $folders = "`$env:USERPROFILE = '$place'; `$env:APPDATA = '$place\AppData\Roaming'; `$env:LOCALAPPDATA = '$place\AppData\Local'; `$env:TEMP = `$env:TMP = '$place\AppData\Local\Temp'"
  "$folders`n& { $script } *>&1 | Out-File C:\try\$n.txt -Encoding utf8`n'end' | Out-File C:\try\$n.end" | Out-File "C:\try\$n.ps1" -Encoding utf8BOM
  Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "C:\try\$n.ps1" -Credential $who -LoadUserProfile -WorkingDirectory C:\try
  for ($i = 0; $i -lt 180 -and !(Test-Path "C:\try\$n.end"); $i++) { Start-Sleep 1 }
  Get-Content "C:\try\$n.txt" -Encoding utf8 -ErrorAction SilentlyContinue | Write-Host
}
$speaks = "'words: ' + (Get-UICulture).Name + ', formats: ' + (Get-Culture).Name + ', list: ' + ((Get-WinUserLanguageList).LanguageTag -join ' ') + ', kept: ' + ((Get-ItemProperty 'HKCU:\Control Panel\Desktop').PreferredUILanguages -join ' ')"
As $speaks
# What a sign-in would do with it.
As "Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name PreferredUILanguages -Value ([string[]]'zh-CN') -Type MultiString"
As $speaks
As "Start-Process C:\try\Lihua-setup.exe; Start-Sleep 6"; Shot 's1-setup'
Get-Process Lihua-setup* -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
As "Start-Process C:\try\Lihua-setup.exe -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait; Get-ChildItem `"`$env:APPDATA\Microsoft\Windows\Start Menu\Programs`" | ForEach-Object Name"
$app = "$place\AppData\Local\Programs\Lihua"
$with = "$PSScriptRoot\$($env:BUNDLE).nshc"; if (Test-Path $with) { Copy-Item $with "$app\nsh\bundle.nshc" -Force; Write-Host 'with another interface' }
As "Start-Process `"`$env:LOCALAPPDATA\Programs\Lihua\Lihua.exe`"; Start-Sleep 8; Get-Process Lihua | ForEach-Object Path"
Start-Sleep 3; Shot 's2-greeting'; Names 's2-greeting'; Say 'at first'
Press '先用示例邮件试试'; Start-Sleep 5; Shot 's3-inbox'; Names 's3-inbox'
$n = 3
foreach ($one in '林梅', 'Tom Whitfield', '周扬') { $n++; $row = Row $one; if ($row) { On $row; Start-Sleep 3; Shot "s$n-letter" } }
Keys '^r'; Start-Sleep 2; Keys '^a'; Set-Clipboard '好的，周六见。我会带上照片。'; Keys '^v'; Start-Sleep 1; Shot 's7-answer'; Keys '{ESC}'; Start-Sleep 1
Keys '^l'; Start-Sleep 2; Shot 's8-later'; Keys '{ESC}'; Start-Sleep 1
$row = Row 'Leslie Grant, '; if ($row) { [Hand]::Right([int]($row.Current.BoundingRectangle.X + 200), [int]($row.Current.BoundingRectangle.Y + 30)); Start-Sleep 2; Shot 's9-menu'; Keys '{ESC}'; Start-Sleep 1 }
Keys '^,'; Start-Sleep 4; Shot 's10-settings'; Names 's10-settings'
App | Stop-Process -Force
