# Downloads the pinned Hunspell dictionaries (American and British
# English, Bangla, Arabic) from
# LibreOffice/dictionaries, checks every SHA-256, and puts them in
# .\dictionaries (or $env:DOCUGRID_DICTIONARIES). The hashes must match
# crates\docugrid-spell\src\lib.rs. The files keep their own licences
# (see docs\phase-3.md); they are data next to the program, not linked in.
$ErrorActionPreference = 'Stop'

$Commit = '79195b017e6d70151337856c59e7d13d311d6630'
$Base   = "https://raw.githubusercontent.com/LibreOffice/dictionaries/$Commit"
$Files  = @(
    @{ Src = 'en/en_US.aff';       Name = 'en_US.aff'; Sha = 'e746c882dd6f303c2c46e7452804b9201115a6942cfeb15f18f8edf774d2e24e' },
    @{ Src = 'en/en_US.dic';       Name = 'en_US.dic'; Sha = 'f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647' },
    @{ Src = 'en/README_en_US.txt'; Name = 'README_en_US.txt'; Sha = '' },
    @{ Src = 'en/en_GB.aff';       Name = 'en_GB.aff'; Sha = '0fd6ed120ef28957847d98ba5149b117e27116cf81b5aa36208453f6755a36fd' },
    @{ Src = 'en/en_GB.dic';       Name = 'en_GB.dic'; Sha = '04e90f34f5263bf26780e9c4a442e9ad16584e227af49ddd1b3b21b01df5b29c' },
    @{ Src = 'en/README_en_GB.txt'; Name = 'README_en_GB.txt'; Sha = '' },
    @{ Src = 'bn_BD/bn_BD.aff';    Name = 'bn_BD.aff'; Sha = '6beeacefab0f691cb415c9ab8de227091a3be65510c3d8c0479513b261e61b97' },
    @{ Src = 'bn_BD/bn_BD.dic';    Name = 'bn_BD.dic'; Sha = 'cfc78b361861a726d22f0654d7c4e0b47f843c4a9e8b605c4c99e91ea683e116' },
    @{ Src = 'bn_BD/COPYING';      Name = 'COPYING_bn_BD.txt'; Sha = '' },
    @{ Src = 'ar/ar.aff';          Name = 'ar.aff';    Sha = 'cec30b8621001e49618feb05aec1984c5fcfbf7d2ec309901d5cbf66585217a3' },
    @{ Src = 'ar/ar.dic';          Name = 'ar.dic';    Sha = '2a3e5367f61c1583734db9d66734f5603e6be5c2d227cf5c5cd7e4ca586e34fe' },
    @{ Src = 'ar/COPYING.txt';     Name = 'COPYING_ar.txt'; Sha = '' }
)

$Root = Split-Path -Parent $PSScriptRoot
$Dest = if ($env:DOCUGRID_DICTIONARIES) { $env:DOCUGRID_DICTIONARIES } else { Join-Path $Root 'dictionaries' }
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
foreach ($f in $Files) {
    $out = Join-Path $Dest $f.Name
    $tmp = "$out.part"
    # The server is busy at times (503): wait a little longer each time.
    for ($try = 1; ; $try++) {
        try {
            Invoke-WebRequest -Uri "$Base/$($f.Src)" -OutFile $tmp -UseBasicParsing
            break
        } catch {
            if ($try -ge 6) { throw }
            Write-Host "$($f.Name): try $try failed, trying again"
            Start-Sleep -Seconds (10 * $try)
        }
    }
    if ($f.Sha) {
        $got = (Get-FileHash -Algorithm SHA256 $tmp).Hash.ToLowerInvariant()
        if ($got -ne $f.Sha) { Remove-Item $tmp -Force; throw "$($f.Name) hash mismatch: $got" }
    }
    Move-Item $tmp $out -Force
}
Write-Host "Dictionaries verified in $Dest"
