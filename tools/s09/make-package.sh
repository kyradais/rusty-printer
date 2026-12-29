#!/usr/bin/env bash
# Build the two portable packages of the program: the server and the client.
#
# The packages are zips. There is no installer in them, and there is nothing to install:
# the person takes the zip out, takes it apart in any folder, and runs the exe. The
# program writes what it needs in the folder of the user, and it reads it back the next
# time, so closing the dashboard loses nothing.
#
# The zips are built with the same time in every file, so the hash of them is the same
# every time they are built, and the hash can be written down in the handoff and be checked
# later.
#
# Usage: tools/s09/make-package.sh [the folder to write the zips in]

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out_dir="${1:-$(dirname "$root")}"

target="x86_64-pc-windows-gnu"
release="$root/target/$target/release"

if [ ! -d "$release" ]; then
    echo "the binaries are not there: $release" >&2
    echo "build them with: cargo build --release --target $target" >&2
    exit 1
fi

# The program that does the printing on Windows.
#
# The server calls SumatraPDF as a child process, so the server cannot print without it.
# It is a program of another author (GPLv3), so it is not in the repository, but it goes
# in the package of the server, so the person who takes the zip can print right away.
#
# It is put here by tools/s09/get-sumatra.sh, which downloads it and checks its hash.
sumatra="$root/third_party/bin/SumatraPDF.exe"

# Make the zip of one of the two programs.
#
# $1 is the name of the console program, $2 is the GUI launcher, and $3 is the zip name.
make_zip() {
    local exe="$1"
    local gui="$2"
    local name="$3"

    for binary in "$exe" "$gui"; do
        if [ ! -f "$release/$binary.exe" ]; then
            echo "the binary is not there: $release/$binary.exe" >&2
            echo "build it with: cargo build --release --target $target" >&2
            exit 1
        fi
    done

    local stage
    stage="$(mktemp -d)"
    cp "$release/$exe.exe" "$release/$gui.exe" "$stage/"
    cp "$here/README-WINDOWS.md" "$stage/"

    # Only the server needs the program that prints.
    if [ "$exe" = "rusty-server" ]; then
        if [ ! -f "$sumatra" ]; then
            echo "the program that prints is not there: $sumatra" >&2
            echo "get it with: tools/s09/get-sumatra.sh" >&2
            exit 1
        fi
        cp "$sumatra" "$stage/"
        cp "$here/SumatraPDF-LICENSE.txt" "$stage/"
    fi

    python3 - "$stage" "$out_dir/$name.zip" <<'PY'
import sys, zipfile, hashlib, os
stage, out = sys.argv[1], sys.argv[2]
names = sorted(os.listdir(stage))
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for name in names:
        info = zipfile.ZipInfo(name, date_time=(2026, 12, 28, 0, 0, 0))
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
    rm -rf "$stage"
}

make_zip rusty-server rusty-server-gui rusty-printer-server
make_zip rusty-client rusty-client-gui rusty-printer-client
