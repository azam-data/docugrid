#!/usr/bin/env bash
# Validates PDFs with veraPDF (the PDF Association's reference validator)
# for PDF/A-2a and PDF/UA-1. veraPDF is fetched from Maven Central at a
# pinned version; Maven checks the downloaded files' checksums.
#
#   ./scripts/verapdf-check.sh report.pdf [more.pdf ...]
#
# Needs Java 11+ and Maven (both preinstalled on GitHub's Ubuntu runners).
set -euo pipefail

VERAPDF_VERSION="1.28.2"

if [ "$#" -eq 0 ]; then
  echo "usage: $0 file.pdf [...]" >&2
  exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cat > "$work/pom.xml" <<POM
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>docugrid.local</groupId>
  <artifactId>verapdf-runner</artifactId>
  <version>1</version>
  <dependencies>
    <dependency>
      <groupId>org.verapdf.apps</groupId>
      <artifactId>greenfield-apps</artifactId>
      <version>${VERAPDF_VERSION}</version>
    </dependency>
  </dependencies>
</project>
POM
mvn -q -B -f "$work/pom.xml" --strict-checksums dependency:copy-dependencies -DoutputDirectory="$work/lib"

status=0
for pdf in "$@"; do
  for flavour in 2a ua1; do
    result="$(java -cp "$work/lib/*" org.verapdf.apps.GreenfieldCliWrapper \
      --flavour "$flavour" --format text "$pdf" 2>/dev/null | grep -E '^(PASS|FAIL)' || true)"
    echo "${result:-ERROR $pdf $flavour (no result)}"
    case "$result" in
      PASS*) ;;
      *)
        status=1
        java -cp "$work/lib/*" org.verapdf.apps.GreenfieldCliWrapper \
          --flavour "$flavour" --format text --verbose "$pdf" 2>/dev/null | head -60 || true
        ;;
    esac
  done
done
exit "$status"
