#!/usr/bin/env bash
# Get the program that does the printing on Windows.
#
# The server calls SumatraPDF as a child process, so the server cannot print without it.
# SumatraPDF is a program of another author (GPLv3), so it is not in the repository, but it
# goes in the package of the server.
#
# This script downloads the portable version of it and checks the hash of it, so the file
# that goes into the package is the file that was asked for.
#
# The hash is the one of the portable 64-bit of the release 3.6.1:
#   98b33a518d42986856d225064b0cd2d3643ecf78cbf84ab873d26cc51877a544
#
# Usage: tools/s09/get-sumatra.sh

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"

version="3.6.1"
url="https://www.sumatrapdfreader.org/dl/rel/$version/SumatraPDF-$version-64.zip"
sha256="98b33a518d42986856d225064b0cd2d3643ecf78cbf84ab873d26cc51877a544"

out_dir="$root/third_party/bin"
out="$out_dir/SumatraPDF.exe"

if [ -f "$out" ]; then
    echo "it is already there: $out"
    exit 0
fi

mkdir -p "$out_dir"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "the program is being fetched: $url"
if ! command -v curl >/dev/null 2>&1; then
    echo "curl is needed to fetch the program" >&2
    exit 1
fi
curl -fsSL -o "$work/sumatra.zip" "$url"

echo "the hash is being checked"
got="$(sha256sum "$work/sumatra.zip" | cut -d' ' -f1)"
if [ "$got" != "$sha256" ]; then
    echo "the hash is not the one that was asked for." >&2
    echo "it should be: $sha256" >&2
    echo "it is:        $got" >&2
    exit 1
fi

python3 - "$work/sumatra.zip" "$work" <<'PY'
import sys, zipfile
archive, work = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(archive) as z:
    names = [n for n in z.namelist() if n.lower().endswith(".exe")]
    if not names:
        raise SystemExit("there is no exe in the archive")
    z.extract(names[0], work)
    print(names[0])
PY

moved="$work/SumatraPDF-$version-64.exe"
if [ ! -f "$moved" ]; then
    moved="$(find "$work" -name 'SumatraPDF*.exe' | head -1)"
fi
cp "$moved" "$out"
chmod +x "$out"

echo "it is there now: $out"
ls -la "$out"
