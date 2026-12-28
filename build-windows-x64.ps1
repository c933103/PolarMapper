param([switch]$BundleBrowser,[string]$BrowserZip,[string]$BrowserSha256,[string]$BrowserUrl)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { throw 'Python 3.11+ is required for the licence consistency gate.' }
if (Test-Path dist) { throw 'dist already exists. Move or remove the old staging directory before building to avoid stale notices.' }
python tools/check_license.py
if ($LASTEXITCODE -ne 0) { throw 'Source licence consistency check failed.' }
python tools/test_check_license.py
if ($LASTEXITCODE -ne 0) { throw 'Licence-check regression tests failed.' }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install official Rust (rustup) for Windows x64 and Visual Studio C++ Build Tools / Windows SDK first.' }
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) { throw 'Rustup is required to install the MSVC target.' }
python tools/prepare_fonts.py
if ($LASTEXITCODE -ne 0) { throw "Font verification failed." }
rustup target add $target
if ($LASTEXITCODE -ne 0) { throw 'Target installation failed.' }
cargo test --locked --target $target -- --test-threads=1
if ($LASTEXITCODE -ne 0) { throw 'Tests failed; no executable released.' }
cargo build --locked --release --target $target
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
New-Item -ItemType Directory -Path dist -Force | Out-Null
Copy-Item "target\$target\release\polar-mapper.exe" 'dist\PolarMapper-x64.exe' -Force
Copy-Item LICENSE,ADDITIONAL-DEPENDENCIES.txt,assets/fonts/NotoSansJP-OFL.txt,RELEASE.md,NOTICE,DATA-RIGHTS.txt,SOURCES.md,source-index.csv,TEST-REPORT.txt,assets/reference/archive-manifest.json,assets/reference/archive-registration.json,assets/reference/extra-photos.json,assets/reference/supplement.json,README.md,THIRD-PARTY.md,ONLINE.md,IMAGERY.md,DEPENDENCIES.txt,assets/reference/catalog.json,assets/reference/registration.json,assets/South-Pole.osm,assets/North-Pole.osm 'dist\' -Force
Copy-Item -Recurse carto dist/
if ($BundleBrowser -or $BrowserZip -or $BrowserUrl) {
  & .\tools\prepare-browser.ps1 -Destination (Join-Path $PSScriptRoot 'dist\auth-browser') -BrowserZip $BrowserZip -BrowserSha256 $BrowserSha256 -BrowserUrl $BrowserUrl
}
python tools/check_license.py --package dist
if ($LASTEXITCODE -ne 0) { throw 'Staged package licence consistency check failed.' }
Get-FileHash 'dist\PolarMapper-x64.exe' -Algorithm SHA256 | Format-List
Write-Output 'Built dist\PolarMapper-x64.exe. Test the native GUI, Level0 handoff and OSM development-server login/upload before live editing.'
