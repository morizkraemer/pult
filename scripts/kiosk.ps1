# Opens Pult full screen in Chrome (or Edge) kiosk mode on a Windows
# touchscreen. No address bar, no pinch zoom, no swipe back, no crash
# bubbles. Leave with Alt+F4.
#
#   powershell -ExecutionPolicy Bypass -File scripts\kiosk.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\kiosk.ps1 http://192.168.1.20:7400
#
# Chrome kiosk does not stop Windows' own edge swipes (notifications, task
# view). For a show machine, run once as administrator:
#   reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows\EdgeUI" /v AllowEdgeSwipe /t REG_DWORD /d 0 /f
# and in Settings > Time & language > Typing > Touch keyboard, show the touch
# keyboard only when no keyboard is attached. Also set sleep to Never.
param([string]$Url = "http://localhost:7400")

$candidates = @(
  $env:PULT_CHROME,
  "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
  "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
  "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe",
  "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
) | Where-Object { $_ -and (Test-Path $_) }
if (-not $candidates) { Write-Error "kiosk.ps1: no Chrome or Edge found; set PULT_CHROME"; exit 1 }
$chrome = @($candidates)[0]

$profileDir = Join-Path $env:LOCALAPPDATA "pult-kiosk"
$flags = @(
  "--kiosk", "--app=$Url",
  "--user-data-dir=$profileDir",
  "--no-first-run", "--no-default-browser-check",
  "--disable-pinch",
  "--overscroll-history-navigation=0",
  "--noerrdialogs", "--disable-session-crashed-bubble", "--disable-infobars",
  "--disable-features=Translate,TouchpadOverscrollHistoryNavigation",
  "--check-for-update-interval=31536000"
)
if ($Url -like "http://*" -and $Url -notlike "http://localhost*" -and $Url -notlike "http://127.0.0.1*") {
  $flags += "--unsafely-treat-insecure-origin-as-secure=$($Url.TrimEnd('/'))"
}
Start-Process -FilePath $chrome -ArgumentList $flags
