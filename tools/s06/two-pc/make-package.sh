#!/usr/bin/env bash
# Build the acceptance package for the run of S06 over two machines.
#
# The package is a zip with the two folders of the two machines, so the files of one machine
# are never in the folder of the other one:
#
#   PC1-SERVER\   the server, and the printer of the office
#   PC2-CLIENT\   the client, and the user
#
# The zip is built with the same time in every file, so its hash is the same every time it is
# built, and the hash can be written in the handoff and be checked later.
#
# Usage: tools/s06/two-pc/make-package.sh [the folder to write the zip in]

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
out_dir="${1:-$(dirname "$root")}"

target="x86_64-pc-windows-gnu"
release="$root/target/$target/release"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

pc1="$stage/PC1-SERVER"
pc2="$stage/PC2-CLIENT"
mkdir -p "$pc1" "$pc2"

# The binaries of Windows. They are built with:
#   cargo build --release --target $target
for exe in rusty-server rusty-cli; do
    if [ ! -f "$release/$exe.exe" ]; then
        echo "the binary is not there: $release/$exe.exe" >&2
        echo "build it with: cargo build --release --target $target" >&2
        exit 1
    fi
    cp "$release/$exe.exe" "$pc1/"
done

for exe in rusty-client; do
    if [ ! -f "$release/$exe.exe" ]; then
        echo "the binary is not there: $release/$exe.exe" >&2
        echo "build it with: cargo build --release --target $target" >&2
        exit 1
    fi
    cp "$release/$exe.exe" "$pc2/"
done

# The scripts of the run and the readmes.
cp "$here/PC1-SERVER/pc1.cmd" "$here/PC1-SERVER/pc1.ps1" "$here/PC1-SERVER/README-PC1.md" "$pc1/"
cp "$here/PC2-CLIENT/pc2.cmd" "$here/PC2-CLIENT/pc2.ps1" "$here/PC2-CLIENT/README-PC2.md" "$pc2/"
cp "$here/README-TWO-PC.md" "$stage/"

# The zip, with the same time in every file.
python3 - "$stage" "$out_dir/s06-two-pc.zip" <<'PY'
import sys, zipfile, hashlib, os
stage, out = sys.argv[1], sys.argv[2]
names = []
for root, dirs, files in os.walk(stage):
    dirs.sort()
    for name in sorted(files):
        full = os.path.join(root, name)
        names.append((os.path.relpath(full, stage).replace(os.sep, "/"), full))
names.sort()
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for name, full in names:
        info = zipfile.ZipInfo(name, date_time=(2026, 12, 17, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o755 << 16
        with open(full, "rb") as handle:
            z.writestr(info, handle.read())
data = open(out, "rb").read()
print(out)
print(len(data), "bytes")
print("sha256", hashlib.sha256(data).hexdigest())
for name, _ in names:
    print("  ", name)
PY
