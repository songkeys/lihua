# GitHub's machines with an Arm processor open a window by themselves, at any time and over the app: Linux for Windows
# wants to be updated. This ends it for as long as the machine runs. Hidden, it would still keep the keys.
while ($true) { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 }
