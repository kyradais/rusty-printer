# PC1 — the server

This folder is for the **first PC**: the one with the **printer** on it, and the one that runs
the server of rusty-printer.

The client of PC2 sends the documents here, and they come out of the printer of this
machine.

## What is in this folder

| file | what it is |
|---|---|
| `rusty-server.exe` | the server |
| `rusty-cli.exe` | only to list the printers of this machine |
| `SumatraPDF.exe` | **you put it here**, see below |
| `pc1.cmd` | the run of this PC, all in one |
| `pc1.ps1` | what `pc1.cmd` calls |
| `README-PC1.md` | this page |

The result of the run goes to `C:\rusty-pc1\result\`.

## What you need

### SumatraPDF

The print goes through SumatraPDF. **The run downloads it by itself** when it is not next to
`pc1.cmd`: the portable version, which is a zip of one file that does not touch the machine.

```text
https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip
```

The sha256 of the file of version 3.6.1 64-bit that is used here is
`719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`, and the run checks it.
A file with another hash is not used.

The file is **not** in the package, because SumatraPDF is GPLv3 and the conditions of that
license are not ours to settle. Put the portable `SumatraPDF.exe` next to `pc1.cmd` and the
download is skipped.

**Or use a printer that is already on this machine.** If the driver *Microsoft Print To PDF*
is not there, the run stops and says so. Any other printer of this machine works too, but
then the document comes out on paper and there is nothing to look at afterwards.

### The firewall

As administrator, once:

```text
netsh advfirewall firewall add rule name="rusty-printer server" dir=in action=allow protocol=TCP localport=47631
netsh advfirewall firewall add rule name="rusty-printer discovery" dir=in action=allow protocol=UDP localport=47632
```

### The address of this machine

```text
ipconfig
```

The IPv4 of this machine on the network that PC2 is on. It is something like `192.168.1.10`.
**It is not `127.0.0.1`** — that is this machine itself, and PC2 is not this machine.

## The run

As administrator, in this folder:

```text
pc1.cmd
```

It asks for two things:

1. **the PIN** — six digits, for example `246810`. The same PIN is given on PC2. It is never
   written down and never logged: the server keeps only a hash of it.
2. **the address of this machine** — it finds one by itself and asks whether it is right.

Then it:

- makes the printer of the test on a **file port**, so the PDF lands in a file with a known
  name. **The printers of Windows are never touched.** It removes the printer and the port at
  the end.
- makes a profile that points at that printer,
- sets the PIN,
- starts the server on the port **47631** (the API) and on the port **47632** (the discovery),
- writes the address, the id of the profile and the fingerprint of the certificate in
  `C:\rusty-pc1\result\pc1-info.txt`.

**The server keeps running until this window is closed.** Leave it open while PC2 runs.

## What to give PC2

Out of `C:\rusty-pc1\result\pc1-info.txt`:

```text
address=192.168.1.10
pin=246810
profile=6f9630adf841ba96006413518872ff45
```

The **address** and the **PIN** and the **id of the profile** are what PC2 asks for.

## The result

| file | what it is |
|---|---|
| `pc1-info.txt` | the address, the PIN, the id of the profile, the fingerprint |
| `report.txt` | the whole run, written as it goes |
| `server.log`, `server.err` | what the server said |
| `printed\printed.pdf` | **the PDF that came out of the printer** |

Zip `C:\rusty-pc1\result` and send it back.

## When it does not work

**"the driver 'Microsoft Print To PDF' is not installed"** — the run needs a printer. Either
that driver is there, or the machine has another printer and the profile of it is made by
hand (see `README-TWO-PC.md`).

**"the port is NOT in the list of the ports"** — the run needs administrator rights, because
the printer port has to be made.

**PC2 finds nothing** — the firewall of this machine (the rules above), or the router
isolates the two machines from each other. The client of PC2 can still reach the server by
the address of this machine, so the run can go on.

**The document does not come out** — is SumatraPDF in this folder? `server.err` says what went
wrong.
