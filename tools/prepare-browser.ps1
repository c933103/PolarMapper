# Build-time packaging only. Does not launch or install the browser, change the
# default browser, edit browser preferences, or access browser credentials.
param(
  [Parameter(Mandatory=$true)][string]$Destination,
  [string]$BrowserZip,
  [string]$BrowserSha256,
  [string]$BrowserUrl
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if (Test-Path $Destination) { throw 'Browser destination already exists. Use a clean staging directory; never overwrite a live browser profile.' }
$work = Join-Path ([IO.Path]::GetTempPath()) ('polar-browser-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
  if (-not $BrowserZip) {
    if (-not $BrowserUrl) {
      $page = (Invoke-WebRequest -Uri 'https://librewolf.net/installation/windows/').Content
      $m = [regex]::Match($page,'https://dl\.librewolf\.net/librewolf/([0-9.]+-\d+)/librewolf-\1-windows-x86_64-portable\.zip')
      if (-not $m.Success) { throw 'Could not discover the current official portable x64 archive. Specify -BrowserZip and the published -BrowserSha256 instead.' }
      $BrowserUrl = $m.Value
    }
    $m = [regex]::Match($BrowserUrl,'^https://dl\.librewolf\.net/librewolf/([0-9.]+-\d+)/librewolf-\1-windows-x86_64-portable\.zip$')
    if (-not $m.Success) { throw 'Browser URL must identify an official LibreWolf x64 portable release.' }
    $version = $m.Groups[1].Value
    $file = 'librewolf-' + $version + '-windows-x86_64-portable.zip'
    if (-not $BrowserSha256) {
      $checksumText = $null
      foreach ($checksumUrl in @("$BrowserUrl.sha256sum", "https://librewolf.dev/librewolf/bsys6/releases/download/$version/$file.sha256sum")) {
        try { $checksumText = (Invoke-WebRequest -Uri $checksumUrl).Content; if ($checksumText -match '(?i)^[a-f0-9]{64}(\s|$)') { break }; $checksumText = $null } catch { $checksumText = $null }
      }
      if (-not $checksumText) { throw 'Official checksum unavailable. Supply the independently verified release SHA-256; refusing unverified download.' }
      $BrowserSha256 = [regex]::Match([string]$checksumText,'(?i)^[a-f0-9]{64}').Value
    }
    $BrowserZip = Join-Path $work $file
    Invoke-WebRequest -Uri $BrowserUrl -OutFile $BrowserZip
  }
  if ($BrowserSha256 -notmatch '^[0-9a-fA-F]{64}$') { throw 'A published, verified SHA-256 is required.' }
  $actual = (Get-FileHash -LiteralPath $BrowserZip -Algorithm SHA256).Hash
  if ($actual -ine $BrowserSha256) { throw 'Portable archive SHA-256 mismatch.' }
  # Reject traversal and symlink entries before unpacking.
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $BrowserZip).Path)
  try {
    $total = 0L
    foreach ($e in $zip.Entries) {
      $name = $e.FullName.Replace('\','/')
      if ($name.StartsWith('/') -or $name.Contains(':') -or ($name.Split('/') -contains '..')) { throw 'Unsafe archive entry.' }
      if ((($e.ExternalAttributes -shr 16) -band 0xF000) -eq 0xA000) { throw 'Symlink entry refused.' }
      $total += $e.Length
      if ($total -gt 2GB) { throw 'Unexpectedly large extracted browser.' }
    }
  } finally { $zip.Dispose() }
  $extract = Join-Path $work 'extract'
  Expand-Archive -LiteralPath $BrowserZip -DestinationPath $extract
  $launchers = @(Get-ChildItem -LiteralPath $extract -Recurse -File -Filter 'LibreWolf-Portable.exe')
  if ($launchers.Count -ne 1) { throw 'Unexpected portable archive structure.' }
  $root = $launchers[0].Directory.FullName
  $engine = Join-Path $root 'LibreWolf\librewolf.exe'
  if (-not (Test-Path -LiteralPath $engine)) { throw 'Expected LibreWolf browser engine missing.' }
  $sig = Get-AuthenticodeSignature -LiteralPath $engine
  if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'OSSign|Scheibling Consulting') { throw 'Browser engine signature could not be verified against the documented publisher.' }
  # Retain the full unmodified publisher package, including license notices and
  # updater. Do not redistribute user profiles. Refer to THIRD-PARTY.md.
  # The publisher archive may itself include a clean default profile template.
  New-Item -ItemType Directory -Path $Destination | Out-Null
  Get-ChildItem -LiteralPath $root -Force | Copy-Item -Destination $Destination -Recurse -Force
  @("Archive: $([IO.Path]::GetFileName($BrowserZip))", "SHA256: $actual", "Source: https://librewolf.net/installation/windows/", "Release sources: https://librewolf.dev/librewolf/bsys6/releases", "Launcher source: https://librewolf.dev/librewolf/portable", "Engine signer: $($sig.SignerCertificate.Subject)") | Set-Content -LiteralPath (Join-Path $Destination 'POLAR-BROWSER-PROVENANCE.txt') -Encoding UTF8
  Write-Output "Prepared separate portable browser: $Destination"
} finally { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
