# Downloads the pinned DuckDB library, checks both SHA-256 hashes, and puts
# duckdb.dll next to the binaries in target\debug and target\release (where
# the data worker and the tests load it from). The hashes must match
# crates\dgd-dataworker\src\duck.rs.
$ErrorActionPreference = 'Stop'

$Version   = '1.5.4'
$ZipSha256 = '74e73afd3b010c6f310e14a961fff679f876952bc196f82584b0e2e76d11a91f'
$DllSha256 = '16c1ea3802c81ebfe68778e65bf7742222487c8d6f8f1f2e5dd86857ea75c6ee'
$Url       = "https://github.com/duckdb/duckdb/releases/download/v$Version/libduckdb-windows-amd64.zip"

$Root   = Split-Path -Parent $PSScriptRoot
$Target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
$Work   = Join-Path ([System.IO.Path]::GetTempPath()) ("duckdb-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $Work | Out-Null
try {
    $Zip = Join-Path $Work 'duckdb.zip'
    Invoke-WebRequest -Uri $Url -OutFile $Zip -UseBasicParsing
    $got = (Get-FileHash -Algorithm SHA256 $Zip).Hash.ToLowerInvariant()
    if ($got -ne $ZipSha256) { throw "DuckDB download hash mismatch: $got" }

    Expand-Archive -Path $Zip -DestinationPath (Join-Path $Work 'lib') -Force
    $Dll = Join-Path $Work 'lib\duckdb.dll'
    $got = (Get-FileHash -Algorithm SHA256 $Dll).Hash.ToLowerInvariant()
    if ($got -ne $DllSha256) { throw "duckdb.dll hash mismatch: $got" }

    foreach ($p in 'debug', 'release') {
        $dir = Join-Path $Target $p
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Copy-Item $Dll (Join-Path $dir 'duckdb.dll') -Force
    }
    Write-Host "DuckDB $Version verified and copied to $Target\{debug,release}"
}
finally {
    Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
}
