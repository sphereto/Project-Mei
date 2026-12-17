# Builds the Stage app and packs a test folder you can run on a Windows machine.
#
#   ./scripts/package-windows.ps1                  # debug build: shows a console with logs (best for testing)
#   ./scripts/package-windows.ps1 -Profile release # optimized build: no console window
#
# Output: dist-windows/DesktopCompanion-test/   (stage-app.exe, run-stage.ps1, README.txt)
#         dist-windows/DesktopCompanion-test.zip
param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug"
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root

# 1. Dependencies and build. `tauri build` builds the renderer first, then the app with it embedded.
pnpm install --frozen-lockfile
if ($LASTEXITCODE -ne 0) { throw "pnpm install failed" }

$buildArgs = @("tauri", "build", "--no-bundle")
if ($Profile -eq "debug") { $buildArgs += "--debug" }
Push-Location (Join-Path $root "apps/stage")
try {
    pnpm @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
}
finally {
    Pop-Location
}

# 2. Collect the files.
$exe = Join-Path $root "apps/stage/src-tauri/target/$Profile/stage-app.exe"
if (-not (Test-Path $exe)) { throw "expected $exe but it was not built" }

$out = Join-Path $root "dist-windows/DesktopCompanion-test"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Path $out | Out-Null
Copy-Item $exe (Join-Path $out "stage-app.exe")

@'
# Starts the Stage with logging and the debug overlay switched on.
# Quit from the tray icon (right-click, Quit Companion), or press Ctrl+C in this window.
$env:COMPANION_LOG = "1"      # print click-through changes and hit-map updates
$env:COMPANION_DEBUG = "1"    # green outline of where she can be clicked, plus fps and render tier
# $env:COMPANION_QUALITY = "low"                 # low | medium | high
# $env:COMPANION_MODEL = "C:\path\to\model.vrm"  # a VRM file; otherwise a placeholder figure is used
# $env:COMPANION_AUTOQUIT_SECS = "60"            # exit by itself after this many seconds
& "$PSScriptRoot\stage-app.exe"
'@ | Set-Content -Path (Join-Path $out "run-stage.ps1") -Encoding UTF8

@"
Desktop Companion, Stage test build ($Profile)
==============================================

Start it:  right-click run-stage.ps1, "Run with PowerShell"   (or run stage-app.exe directly)

If Windows says "Windows protected your PC" (the file is not signed): More info, then Run anyway.
It needs the WebView2 runtime, which Windows 10 (22H2) and 11 normally already have.

What to check
  1. She appears at the bottom right, with a green outline if started through run-stage.ps1.
  2. She blinks, breathes, and looks at your cursor.
  3. Click the desktop and other windows right next to her: they must respond. Click her: the console prints
     "click-through OFF"; it prints "ON" after the cursor leaves.
  4. Play something full screen (F11 in a browser): she hides, and returns when you leave full screen.
  5. Drag another window over her feet: does she stay on top?
  6. Quit from the tray icon.

To use your own model: set COMPANION_MODEL in run-stage.ps1 to a .vrm file, or put it at assets-local\model.vrm
next to the project.

If something is wrong, copy the text from the console window (and say what you saw on screen).
"@ | Set-Content -Path (Join-Path $out "README.txt") -Encoding UTF8

$zip = Join-Path $root "dist-windows/DesktopCompanion-test.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $out "*") -DestinationPath $zip

Write-Host ""
Write-Host "Built ($Profile): $out"
Write-Host "Zip:              $zip"
