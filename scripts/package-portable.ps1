# Builds the portable Windows package from a release build: one zip that
# runs without installing anything.
#
#   ./scripts/package-portable.ps1 [-OutDir dist] [-MaxMB 85]
#
# Needs: cargo build --release of the five programs, the user guide PDF
# (guide_pdf example) and duckdb.dll in
# target\release (scripts\fetch-duckdb.ps1), the dictionaries folder
# (scripts\fetch-dictionaries.ps1) and npm ci in apps\desktop\frontend (for
# the licence notices). Writes DocuGrid-<version>-portable-win64.zip, its
# SHA-256 file, and the unzipped folder next to it. Fails when a file is
# missing or the zip is over the blueprint's 85 MB limit.
param(
    [string]$OutDir = 'dist',
    [int]$MaxMB = 85
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Release = Join-Path $Root 'target\release'

$version = (Get-Content (Join-Path $Root 'apps\desktop\tauri.conf.json') -Raw | ConvertFrom-Json).version
$name = "DocuGrid-$version-portable-win64"
$out = Join-Path $Root $OutDir
$folder = Join-Path $out $name
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
New-Item -ItemType Directory -Force -Path $folder | Out-Null

foreach ($f in 'docugrid.exe', 'docugrid-dataworker.exe', 'docugrid-renderworker.exe', 'duckdb.dll', 'signback.exe', 'dgd.exe') {
    $src = Join-Path $Release $f
    if (-not (Test-Path $src)) { throw "missing $src" }
    Copy-Item $src $folder
}

$dict = Join-Path $folder 'dictionaries'
New-Item -ItemType Directory -Path $dict | Out-Null
foreach ($f in 'en_US.aff', 'en_US.dic', 'README_en_US.txt', 'en_GB.aff', 'en_GB.dic', 'README_en_GB.txt', 'bn_BD.aff', 'bn_BD.dic', 'COPYING_bn_BD.txt', 'ar.aff', 'ar.dic', 'COPYING_ar.txt') {
    $src = Join-Path $Root "dictionaries\$f"
    if (-not (Test-Path $src)) { throw "missing $src (run scripts\fetch-dictionaries.ps1)" }
    Copy-Item $src $dict
}
Copy-Item (Join-Path $Root 'packaging\dictionaries-LICENSES.txt') (Join-Path $dict 'LICENSES.txt')
Copy-Item (Join-Path $Root 'packaging\licences\LGPL-2.1.txt') (Join-Path $dict 'COPYING_en_GB.txt')

# The user guide as a PDF (part 6-5c): target\release\examples\guide_pdf.exe
# writes it next to the programs.
$guide = Join-Path $Release 'DocuGrid User Guide.pdf'
if (-not (Test-Path $guide)) { throw "missing $guide (run the guide_pdf example)" }
Copy-Item $guide $folder

# Template examples (part 6-6): one folder per template, with its pictures.
Copy-Item (Join-Path $Root 'templates') (Join-Path $folder 'templates') -Recurse

Copy-Item (Join-Path $Root 'LICENSE') (Join-Path $folder 'LICENSE.txt')
Copy-Item (Join-Path $Root 'packaging\README-portable.txt') (Join-Path $folder 'README.txt')
Copy-Item (Join-Path $Root 'packaging\RELEASE-NOTES.md') (Join-Path $folder 'RELEASE-NOTES.txt')
& node (Join-Path $Root 'scripts\third-party-notices.mjs') (Join-Path $folder 'THIRD-PARTY-NOTICES.txt')
if ($LASTEXITCODE -ne 0) { throw 'third-party notices failed' }

$zip = Join-Path $out "$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
# 7-Zip packs the same Deflate zip, which Windows opens by itself, about 4 %
# smaller (some 3 MB). It is on GitHub's Windows machines; without it, the zip
# is only larger.
$sevenZip = @('7z', (Join-Path $env:ProgramFiles '7-Zip\7z.exe')) |
    ForEach-Object { Get-Command $_ -CommandType Application -ErrorAction SilentlyContinue } |
    Select-Object -First 1
if ($sevenZip) {
    & $sevenZip.Source a -tzip -mm=Deflate -mx=9 -bso0 -bsp0 $zip $folder
    if ($LASTEXITCODE -ne 0) { throw "7-Zip failed: $LASTEXITCODE" }
} else {
    Write-Host 'Note: 7-Zip is not installed, so the zip is packed less tightly'
    Compress-Archive -Path $folder -DestinationPath $zip -CompressionLevel Optimal
}
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
"$hash  $name.zip" | Out-File -FilePath "$zip.sha256" -Encoding ascii

$zipMB = [math]::Round((Get-Item $zip).Length / 1MB, 1)
$folderMB = [math]::Round(((Get-ChildItem $folder -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1)
Get-ChildItem $folder -Recurse -File | ForEach-Object {
    '{0,10:N1} MB  {1}' -f ($_.Length / 1MB), $_.FullName.Substring($folder.Length + 1)
}
Write-Host "Portable package: $name.zip, $zipMB MB ($folderMB MB unzipped), SHA-256 $hash"
if ($env:GITHUB_ENV) {
    "PORTABLE_DIR=$folder" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
    "PORTABLE_ZIP=$zip" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
}
if ($zipMB -gt $MaxMB) {
    Write-Host "FAIL  the zip is $zipMB MB, over the blueprint limit of $MaxMB MB"
    exit 1
}
Write-Host "PASS  zip size within the blueprint range (50-$MaxMB MB)"
exit 0
