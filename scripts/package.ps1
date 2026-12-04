# Builds the release exe and the portable folder dist\TusTran\ (+ a zip).
# Run from anywhere: powershell -ExecutionPolicy Bypass -File scripts\package.ps1
# A config.json next to the exe turns on portable mode: settings and log stay
# in that folder. An existing config.json is kept, so repackaging never resets
# the settings of a portable copy that is in use.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) { $cargo = "cargo" }
& $cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$out = Join-Path $root "dist\TusTran"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "target\release\tustran.exe" (Join-Path $out "TusTran.exe") -Force
Copy-Item "packaging\HUONG-DAN.txt" $out -Force
Copy-Item "LICENSE" (Join-Path $out "LICENSE.txt") -Force

$defaults = @'
{
  "hotkey": "Alt+F1",
  "toggle_hotkey": "Alt+F12",
  "ocr_hotkey": "Alt+F2",
  "tesseract_path": "",
  "source_lang": "auto",
  "target_lang": "vi",
  "fallback_target_lang": "ja",
  "auto_translate": false,
  "engine": "google_free",
  "request_timeout": 8,
  "restore_clipboard": true,
  "close_on_focus_out": true,
  "font_size": 11,
  "popup_width": 480,
  "engines": {}
}
'@
$config = Join-Path $out "config.json"
if (-not (Test-Path $config)) {
    # UTF-8 without BOM
    [IO.File]::WriteAllText($config, $defaults, (New-Object Text.UTF8Encoding $false))
}

$zip = Join-Path $root "dist\TusTran-portable.zip"
$staging = Join-Path $env:TEMP ("TusTran-package-" + [guid]::NewGuid())
New-Item -ItemType Directory $staging | Out-Null
try {
    # The zip gets a clean copy: no log, default settings.
    $clean = Join-Path $staging "TusTran"
    New-Item -ItemType Directory $clean | Out-Null
    Copy-Item (Join-Path $out "TusTran.exe"), (Join-Path $out "HUONG-DAN.txt"), (Join-Path $out "LICENSE.txt") $clean
    [IO.File]::WriteAllText((Join-Path $clean "config.json"), $defaults, (New-Object Text.UTF8Encoding $false))
    Compress-Archive -Path $clean -DestinationPath $zip -Force
} finally {
    Remove-Item $staging -Recurse -Force
}

Write-Host "Portable folder: $out"
Write-Host "Zip:             $zip"
