#!/usr/bin/env bash
# Build the acceptance package for the Windows run of S05.
#
# The package is a zip with the Windows binaries and the scripts of the run. It is built with
# the same time in every file, so its hash is the same every time it is built, and the hash
# can be written in the handoff and be checked later.
#
# Usage: tools/s05/make-package.sh [the folder to write the zip in]

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out_dir="${1:-$(dirname "$root")}"

target="x86_64-pc-windows-gnu"
release="$root/target/$target/release"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

# The binaries of Windows. They are built with:
#   cargo build --release --target $target
for exe in rusty-server rusty-cli; do
    if [ ! -f "$release/$exe.exe" ]; then
        echo "the binary is not there: $release/$exe.exe" >&2
        echo "build it with: cargo build --release --target $target" >&2
        exit 1
    fi
    cp "$release/$exe.exe" "$stage/"
done

# The scripts of the run and the readme.
for file in run-s05.cmd run-s05.ps1 api-client.ps1 test-api-client.ps1 test-api-live.ps1 README-WINDOWS.md; do
    cp "$here/$file" "$stage/"
done

# The zip, with the same time in every file.
python3 - "$stage" "$out_dir/s05-print.zip" <<'PY'
import sys, zipfile, hashlib, os
stage, out = sys.argv[1], sys.argv[2]
names = sorted(os.listdir(stage))
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for name in names:
        info = zipfile.ZipInfo(name, date_time=(2026, 12, 17, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o755 << 16
        with open(os.path.join(stage, name), "rb") as handle:
            z.writestr(info, handle.read())
data = open(out, "rb").read()
print(out)
print(len(data), "bytes")
print("sha256", hashlib.sha256(data).hexdigest())
for name in names:
    print("  ", name)
PY
