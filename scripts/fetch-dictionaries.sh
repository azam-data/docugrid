#!/usr/bin/env bash
# Linux/macOS twin of fetch-dictionaries.ps1: downloads the pinned Hunspell
# dictionaries and checks every SHA-256 (must match docugrid-spell).
set -euo pipefail

COMMIT=79195b017e6d70151337856c59e7d13d311d6630
BASE="https://raw.githubusercontent.com/LibreOffice/dictionaries/$COMMIT"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="${DOCUGRID_DICTIONARIES:-$ROOT/dictionaries}"
mkdir -p "$DEST"

fetch() { # src name sha
  local tmp="$DEST/$2.part"
  curl -sSfL --retry 3 -o "$tmp" "$BASE/$1"
  if [ -n "$3" ]; then
    echo "$3  $tmp" | sha256sum -c --quiet - || { rm -f "$tmp"; echo "$2 hash mismatch" >&2; exit 1; }
  fi
  mv "$tmp" "$DEST/$2"
}

fetch en/en_US.aff en_US.aff e746c882dd6f303c2c46e7452804b9201115a6942cfeb15f18f8edf774d2e24e
fetch en/en_US.dic en_US.dic f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647
fetch en/README_en_US.txt README_en_US.txt ""
fetch en/en_GB.aff en_GB.aff 0fd6ed120ef28957847d98ba5149b117e27116cf81b5aa36208453f6755a36fd
fetch en/en_GB.dic en_GB.dic 04e90f34f5263bf26780e9c4a442e9ad16584e227af49ddd1b3b21b01df5b29c
fetch en/README_en_GB.txt README_en_GB.txt ""
fetch bn_BD/bn_BD.aff bn_BD.aff 6beeacefab0f691cb415c9ab8de227091a3be65510c3d8c0479513b261e61b97
fetch bn_BD/bn_BD.dic bn_BD.dic cfc78b361861a726d22f0654d7c4e0b47f843c4a9e8b605c4c99e91ea683e116
fetch bn_BD/COPYING COPYING_bn_BD.txt ""
fetch ar/ar.aff ar.aff cec30b8621001e49618feb05aec1984c5fcfbf7d2ec309901d5cbf66585217a3
fetch ar/ar.dic ar.dic 2a3e5367f61c1583734db9d66734f5603e6be5c2d227cf5c5cd7e4ca586e34fe
fetch ar/COPYING.txt COPYING_ar.txt ""
echo "Dictionaries verified in $DEST"
