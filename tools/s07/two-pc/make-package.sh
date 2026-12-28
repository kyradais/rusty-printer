#!/usr/bin/env bash
# Make the package of the run of S07 over two machines.
#
# PC1 gets the server and the tool of the command line. PC2 gets the client. Both get the
# scripts of the run.
#
# The result is a zip file in the folder above `tools`.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
out="${1:-/home/ubuntu/azalea-projects/s07-two-pc.zip}"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

target="x86_64-pc-windows-gnu"
cargo="${CARGO:-$HOME/.cargo/bin/cargo}"

echo "the build for $target"
(cd "$root" && "$cargo" build --offline --release --target "$target" -p rusty-server -p rusty-client)

bin="$root/target/$target/release"
for exe in rusty-server.exe rusty-cli.exe rusty-client.exe; do
    if [ ! -f "$bin/$exe" ]; then
        echo "the file $bin/$exe is not there. The build did not make it."
        exit 1
    fi
done

echo "the package is put together"
mkdir -p "$stage/PC1-SERVER" "$stage/PC2-CLIENT"
cp "$here/PC1-SERVER/"* "$stage/PC1-SERVER/"
cp "$here/PC2-CLIENT/"* "$stage/PC2-CLIENT/"
cp "$bin/rusty-server.exe" "$bin/rusty-cli.exe" "$stage/PC1-SERVER/"
cp "$bin/rusty-client.exe" "$stage/PC2-CLIENT/"

cat > "$stage/README-TWO-PC.md" <<'EOF'
# The run of S07 over two machines

S07 is the client service: the printer of a profile is installed on the machine of the user,
and the documents that are printed to it go to the server.

This package has two folders:

- `PC1-SERVER` — the machine of the server. It prints with SumatraPDF, so the server really
  prints something.
- `PC2-CLIENT` — the machine of the user. It installs the printer of the profile, starts the
  service, prints a document the way an application does, and waits for the job to arrive on
  the server.

## What is needed

- Two Windows machines, Windows 10 or Windows 11.
- The rights of an administrator on both machines. The printer port and the service have to
  be made, and that needs the rights.
- The two machines have to reach each other on the port 47631 (the API of the server) and on
  the port 47632 (the discovery). The script of PC1 makes the rules of the firewall, when it
  is run as an administrator.
- SumatraPDF on PC1. The script downloads it when it is not there, and it checks the hash of
  the file. SumatraPDF is not in this package, because it is under the GPLv3.

## The run

1. On PC1: right-click `PC1-SERVER\pc1.cmd` and run it as an administrator.
2. It asks for the PIN of the server. It has to be six digits. Remember it.
3. It asks whether the address it found is the one that PC2 can reach. If it is not, give it
   the right one.
4. It says the id of the profile. Leave the window open.
5. On PC2: right-click `PC2-CLIENT\pc2-repeat.cmd` and run it as an administrator. It does
   three turns in a row, so a fault that comes and goes is seen.
6. It asks for the same PIN, once. The PIN is never written in a file.
7. The summary of the turns is in `PC2-CLIENT\result\summary.txt`. It says how many turns
   passed. The report of one turn is in `PC2-CLIENT\result\run-01\report.txt`, and the last
   line of it says `the result is: PASSED` or `the result is: FAILED`.
8. On PC1 press the key `S`. The printer of the test and its port are taken away, and the
   document that came out of the printer is kept as
   `PC1-SERVER\result\the-document-of-pc2.pdf`.

## The real printer of PC1 — `PC1-SERVER\pc1-choose.cmd`

When the documents of PC2 have to come out of a real printer of PC1, on paper, this is the
way. The window of PC1 asks for the PIN and then shows the printers of the machine, and the
number of the printer that is wanted is typed. A profile is made for that printer, so the
documents of PC2 go straight to it.

The printer that is chosen belongs to the person, so it is used as it is and it is never
taken away at the end of the run.

The proof of the print is then the queue of the printer: the window of PC1 says when the
document of PC2 went into it. The file `the-document-of-pc2.pdf` is only made by the run with
the printer of the test, because that one prints into a file.

## The print by the person — `PC2-CLIENT\pc2-manual.cmd`

Use this one when the print has to come from a real application of the person: a browser, or
Word. The run shows the name of the printer in big letters and waits, and the document of
the person comes in and the run goes on. The name of the application is read out of the
document itself, so the report says where the print came from.

The steps are in `PC2-CLIENT\README-PC2.md`.

## What the run proves

- the client pairs with the server,
- the printer of the profile appears in *Devices and Printers*,
- the service of the client is installed and starts,
- a document printed by an application (Word when it is there, otherwise Notepad) reaches the
  server as a job, and the server prints it,
- the document really comes out of the printer of the server as a PDF, and the PDF is kept,
- the printer and its port are taken away again, and the printers of the user are left alone.

## The note on the discovery

The discovery is a broadcast on the UDP port 47632. A broadcast does not go out of the network
of the machine, so the discovery only finds the server when the two machines are in the same
network. When they are not, the run asks for the address of PC1 by hand, and it goes on.
That is a property of the network and not a fault of the program.
EOF

cat > "$stage/PC1-SERVER/README-PC1.md" <<'EOF'
# PC1 — the server

Run `pc1.cmd` as an administrator.

It makes the rules of the firewall, sets the PIN, makes a profile that prints with
SumatraPDF, starts the server, and says the id of the profile and the address of the machine.

Leave the window open while PC2 runs.

## The printer of the person — `pc1-choose.cmd`

This is the way to have the documents of PC2 printed on a real printer of PC1, on paper.

1. Run `pc1-choose.cmd` as an administrator.
2. Give the PIN.
3. The window shows the printers of the machine, with the number of each one. Type the number
   of the printer that the documents of PC2 are to be printed on. Type `0` for the printer of
   the test, that writes a PDF into a file.
4. A profile is made for the printer that was chosen, so the server sends the documents of
   PC2 straight to it.
5. The window waits. When a document of PC2 goes into the queue of the printer, the window
   says so.

The printer that is chosen is used as it is. It is never taken away at the end of the run, it
is not changed in any way, and no port of the test is made for it. The proof of the print is
then the queue of the printer: the document goes in, and the printer takes it away.

The `pc1.cmd` run is the other way: it makes a printer of its own, on a port that is a path
to a file, and the document that comes out of it is kept as `the-document-of-pc2.pdf`. That
file is the proof, and it can be sent. The printer of the person has no such file, because it
prints on paper.

## Stopping the run

The server is stopped with the keys Ctrl+C, or with the key S. Either way the run cleans up
after itself: the server is stopped, the printer of the test and its port are taken away, and
the old files of the last run are deleted — the data of the server with its certificate and
its profiles, the PDF of the test, and the SumatraPDF that was downloaded. So the next run
starts from nothing and the old files cannot get in the way.

Give the switch `-KeepData` when the data of the run has to be looked at afterwards.

The keys Ctrl+C do not cut the run in the middle. The run sees them in the next moment, stops
the server, cleans up, and says its verdict.

**Do not close the window with the key of the mouse.** Closing the window ends the run in the
middle, and the printer of the test and its port stay on the machine. The next run takes them
away and makes them again, so a run that follows such a run is still good. But the run that
was cut has no verdict in it.

## The verdict

The verdict comes from a list of checks and not from a single flag, so a run that was cut in
the middle says FAILED and says what was not done. The checks are in `report.txt` under
`the checks of the run:`.

The summary of the checks is written in `checks.txt` after every check, and not only at the
end of the run. So the file says how the run is going on at every moment, and it is there
even when the window was closed in the middle.

The result is in the folder `result`:

- `report.txt` — what the run did, in order,
- `checks.txt` — the checks of the run and the verdict, written after every check,
- `pc1-info.txt` — the address, the profile, the fingerprint and the printer of the server.
  **The PIN is not in this file.** It is given by a person on both machines.
- `server.log`, `server.err` — what the server said,
- `printed\printed.pdf` — the PDF that the server printed.

The printer of the test and its port are taken away when the run ends.
EOF

cat > "$stage/PC2-CLIENT/README-PC2.md" <<'EOF'
# PC2 — the client

Run `pc2.cmd` as an administrator.

It pairs with the server of PC1, installs the printer of the profile, installs and starts the
service, prints a document the way an application does, waits for the job on the server, and
takes the printer away again.

Give the same PIN that was given on PC1. The PIN is asked for in a way that it is not shown,
and it is never written in a file.

## The print by the person — `pc2-manual.cmd`

This is the way to prove that a print of a real application goes through the print system of
Windows. The run cannot fake it, because the document comes from the application of the
person.

1. On PC1 run `pc1.cmd` as an administrator. It waits and says: `THE SERVER IS RUNNING`.
2. On PC2 run `pc2-manual.cmd` as an administrator. It shows the name of the printer in
   big letters, and it waits.
3. In the browser, or in Word, choose that printer in the list of the printers and print
   anything.
4. The run of PC2 sees the document come in and goes on. The run of PC1 says:
   `THE DOCUMENT OF PC2 CAME OUT OF THE PRINTER`.
5. On PC1 press the key `S`. The printer of the test and its port are taken away, and the
   document that came out of the printer is kept as `the-document-of-pc2.pdf`.

The name of the application that made the document is read out of the document itself, so the
report says whether the print came out of a browser or out of Word, and it does not have to
be told.

Give the switch `-ManualWaitSeconds 900` to wait longer than ten minutes.

## The run of many turns

`pc2.cmd` does one turn. `pc2-repeat.cmd` does three turns, one after the other, and it says
at the end how many of them passed. It is the better way to run the acceptance, because a
fault that comes and goes is only seen when the run is done more than once.

The PIN is asked for once, and it is used for every turn. It is never written in a file.

Give the switch `-Turns 5` to do more turns, or `-Turns 1` to go back to a single turn.

The result of every turn is in a folder of its own under `result`: `run-01`, `run-02`, and so
on. The summary of all the turns is in `result\summary.txt`, and it says for every turn
whether it passed and which checks did not pass.

The summary is written after every turn, and not only at the end of the whole run. So a run
that is cut in the middle still says how far it got and which turn was the one that did not
pass. The same is in `result\verdicts.txt`, which is one small file with the verdict of
every turn. Send that one file when something goes wrong: it says everything that matters,
and the folders of the turns are big.

The window of the run is kept open at the end, so the words of the run can be read. And a
turn that dies leaves something behind: the file `started.txt` says that the turn began, the
file `console.txt` has what the turn said, the file `console.err` has what the turn said on
the error stream, and the report of the turn says how far it got.

At the end of the run of each machine there is a part that says **the acceptance of S07**, and
for every item of the acceptance it says whether this run proved it, and what the proof is.
The verdict of the run says whether the run went well. The acceptance says how much of the
step of the project is done, and what is left. So a run is a known thing and not another
round of trying.

The proof of the print is kept in a file: `PC1-SERVER/result/the-document-of-pc2.pdf` is the
document that came out of the printer of PC1, and `PC2-CLIENT/result/the-print-of-pc2.pdf`
is the document that the print system of Windows wrote on PC2. Both are there to be looked
at and to be sent.

After the first turn the file of the configuration of the client is kept, so the turns after
the first one do not take the time of the pairing again. When a turn does not pair with the
server, the next turn pairs again.

## The result of one turn

The result is in the folder `result`:

- `report.txt` — what the run did, in order. The PIN is shown as `******`,
- `client-*.out`, `client-*.err` — what the client said for each command,
- `service.log`, `service.err` — what the service said.

The printer of the profile and its port are taken away at the end of the run. The printers of
the user are never touched.

## When something hangs

Every call of the client and every call of the print system of Windows has a time of its own.
A call that does not come back in that time is stopped, and the step is said to have failed.
Nothing waits forever.

The steps of the run go one after the other, and a step that fails does not take the whole
run down. The steps that cannot work without it are skipped, the rest is still done, and the
run always comes to its end and always says its verdict. The steps that were skipped are
said out loud under `these steps of the run were skipped:`.

The keys Ctrl+C do not cut the run in the middle either. The run sees them in the next moment,
goes to its end, and says what was done and what was not.
EOF

echo "the zip is made"
rm -f "$out"
python3 - "$stage" "$out" <<'PYEOF'
import os, sys, zipfile
stage, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
    for root, dirs, files in os.walk(stage):
        dirs.sort()
        for name in sorted(files):
            full = os.path.join(root, name)
            rel = os.path.relpath(full, stage).replace(os.sep, "/")
            archive.write(full, rel)
PYEOF
size=$(stat -c%s "$out")
hash=$(sha256sum "$out" | cut -d' ' -f1)
echo "the package is $out"
echo "it is $size bytes"
echo "the sha256 is $hash"
