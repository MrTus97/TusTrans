# Builds dist\TusTran-tesseract.zip: the optional add-on that lets TusTran read
# Vietnamese text in images. TusTran's Settings window downloads it from the
# latest GitHub release (or takes a copy placed next to TusTran.exe) and unzips
# it into its own folder: no installer, no admin rights.
#
# Contents: tesseract.exe and the DLLs it loads, taken unchanged from the
# official Windows build of Tesseract, plus the Vietnamese model. Both
# downloads are pinned to a version and checked against their SHA-256.
#
# Needs 7-Zip (to unpack the official installer) and the tar.exe built into
# Windows 10 1803+ (to make the zip, the same tool TusTran unzips it with).
#   powershell -ExecutionPolicy Bypass -File scripts\package-tesseract.ps1 [-Check]
# -Check runs the packaged tesseract.exe once to prove that no DLL is missing.
param([switch]$Check)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

$setupName = "tesseract-ocr-w64-setup-5.5.3.20260724.exe"
$setupUrl = "https://github.com/tesseract-ocr/tesseract/releases/download/5.5.3/$setupName"
$setupSha256 = "bee9e3434bd94fd65387d9be28cd467a41f61b1275383b55b0f59a1331270ae4"
# Same model family the official installer downloads (LSTM + legacy).
$modelUrl = "https://raw.githubusercontent.com/tesseract-ocr/tessdata/4.1.0/vie.traineddata"
$modelSha256 = "164d9bed7e5a6444586d39434cc1adf4df976cfe23cffd6468e444c94703640a"

# tesseract.exe and every DLL it loads, directly or not (the installer also
# holds training tools and their DLLs, which TusTran does not need).
# Update this list when changing the Tesseract version: -Check catches a gap.
$programFiles = @(
    "tesseract.exe",
    "libarchive-13.dll", "libb2-1.dll", "libbrotlicommon.dll", "libbrotlidec.dll", "libbz2-1.dll",
    "libcurl-4.dll", "libdeflate.dll", "libexpat-1.dll", "libgcc_s_seh-1.dll", "libgif-7.dll",
    "libiconv-2.dll", "libidn2-0.dll", "libintl-8.dll", "libjbig-0.dll", "libjpeg-8.dll",
    "libleptonica-6.dll", "libLerc.dll", "liblz4.dll", "liblzma-5.dll", "libopenjp2-7.dll",
    "libpng16-16.dll", "libpsl-5.dll", "libsharpyuv-0.dll", "libssh2-1.dll", "libstdc++-6.dll",
    "libtesseract-5.dll", "libtiff-6.dll", "libunistring-5.dll", "libwebp-7.dll", "libwebpmux-3.dll",
    "libwinpthread-1.dll", "libzstd.dll", "zlib1.dll"
)

function Get-Verified([string]$Url, [string]$Path, [string]$Sha256) {
    if (-not (Test-Path $Path) -or (Get-FileHash $Path -Algorithm SHA256).Hash -ne $Sha256) {
        Write-Host "Downloading $Url"
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        (New-Object Net.WebClient).DownloadFile($Url, $Path)
    }
    $actual = (Get-FileHash $Path -Algorithm SHA256).Hash
    if ($actual -ne $Sha256) {
        Remove-Item $Path -Force
        throw "SHA-256 mismatch for $Url`n  expected $Sha256`n  got      $actual"
    }
}

$sevenZip = (Get-Command 7z -ErrorAction SilentlyContinue).Source
if (-not $sevenZip) { $sevenZip = Join-Path $env:ProgramFiles "7-Zip\7z.exe" }
if (-not (Test-Path $sevenZip)) { throw "7-Zip not found: install it from https://www.7-zip.org" }
$tar = Join-Path $env:SystemRoot "System32\tar.exe"
if (-not (Test-Path $tar)) { throw "tar.exe not found (needs Windows 10 1803 or later)" }

# Downloads are kept between runs.
$cache = Join-Path $root "target\tesseract-cache"
New-Item -ItemType Directory -Force $cache | Out-Null
$setup = Join-Path $cache $setupName
$model = Join-Path $cache "vie-4.1.0.traineddata"
Get-Verified $setupUrl $setup $setupSha256
Get-Verified $modelUrl $model $modelSha256

$staging = Join-Path $env:TEMP ("TusTran-tesseract-" + [guid]::NewGuid())
try {
    $unpacked = Join-Path $staging "installer"
    & $sevenZip x -y "-o$unpacked" $setup | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "7-Zip could not unpack $setupName" }

    $out = Join-Path $staging "tesseract"
    New-Item -ItemType Directory -Force (Join-Path $out "tessdata\configs") | Out-Null
    foreach ($file in $programFiles) {
        Copy-Item (Join-Path $unpacked $file) $out
    }
    Copy-Item (Join-Path $unpacked "tessdata\configs\tsv") (Join-Path $out "tessdata\configs")
    Copy-Item $model (Join-Path $out "tessdata\vie.traineddata")
    Copy-Item (Join-Path $unpacked "doc\LICENSE") (Join-Path $out "LICENSE-tesseract.txt")
    Copy-Item (Join-Path $unpacked "doc\AUTHORS") (Join-Path $out "AUTHORS-tesseract.txt")
    $notice = @"
Tesseract OCR cho TusTran
=========================
TusTran dùng Tesseract để đọc chữ tiếng Việt trong ảnh. Muốn gỡ thì xóa thư mục này.

Nguồn (không sửa đổi):
- tesseract.exe và các file .dll: lấy từ bản cài chính thức cho Windows
  $setupUrl
  (SHA-256 $setupSha256), bản build của UB Mannheim, https://github.com/UB-Mannheim/tesseract/wiki
- tessdata\vie.traineddata: $modelUrl
- tessdata\configs\tsv: từ cùng bản cài.

Giấy phép:
- Tesseract và dữ liệu tessdata: Apache License 2.0 (LICENSE-tesseract.txt).
- Các DLL còn lại là thư viện mã nguồn mở từ MSYS2 (leptonica, libpng, libjpeg, libtiff,
  libwebp, curl, libarchive, zlib, GCC runtime...), mỗi thư viện theo giấy phép riêng.
  Mã nguồn và giấy phép của từng gói: https://packages.msys2.org
"@
    [IO.File]::WriteAllText((Join-Path $out "README-TusTran.txt"), $notice, (New-Object Text.UTF8Encoding $true))

    if ($Check) {
        $langs = & (Join-Path $out "tesseract.exe") --list-langs --tessdata-dir (Join-Path $out "tessdata") 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0 -or $langs -notmatch "(?m)^vie\s*$") {
            throw "The packaged tesseract.exe does not work (exit code $LASTEXITCODE):`n$langs"
        }
        Write-Host "Check passed: tesseract.exe runs and lists vie"
    }

    New-Item -ItemType Directory -Force (Join-Path $root "dist") | Out-Null
    $zip = Join-Path $root "dist\TusTran-tesseract.zip"
    if (Test-Path $zip) { Remove-Item $zip -Force }
    & $tar -a -cf $zip -C $staging tesseract
    if ($LASTEXITCODE -ne 0) { throw "tar could not create $zip" }
} finally {
    if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
}

$size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "Tesseract add-on: $zip ($size MB)"
