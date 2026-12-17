# The manual test of the print backend (S03)

This is the test that BLUEPRINT S03 asks for: the print backend really prints, on a real
Windows machine, through SumatraPDF.

## What it needs

1. **`rusty-cli.exe`** — next to `run-s03.cmd`. It is the server binary, built for Windows.
2. **`SumatraPDF.exe`** — next to `rusty-cli.exe`, or given with `-Sumatra`. It is **not** in
   this package, because it is GPLv3 and the conditions of that license are not ours to settle.
   Download the **portable** version (a zip of one file, it does not touch the machine):

   ```text
   https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip
   ```

   Unzip it and put `SumatraPDF-3.6.1-64.exe` next to `rusty-cli.exe`, renamed to
   `SumatraPDF.exe`. Or leave it where it is and give the path:

   ```text
   run-s03.cmd -Sumatra "D:\Tools\SumatraPDF-3.6.1-64.exe"
   ```

   The sha256 of the file of version 3.6.1 64-bit that was used here is
   `719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`.

## How to run it

Unzip the package somewhere, put `SumatraPDF.exe` next to `rusty-cli.exe`, and run
`run-s03.cmd` **as administrator** (the printer port has to be made, and that needs
administrator rights).

The result is written to `C:\rusty-s03\result\`:

| File | What it is |
|---|---|
| `report.txt` | the whole run, written as it goes |
| `test.pdf` | the document that is printed |
| `printed/printed.pdf` | the PDF that came out of the printer |

Zip the folder `result` and send it back.

## What it does

1. asks the machine what it is;
2. asks `rusty-cli printers --json` for the printers, the papers and the duplex;
3. makes a **printer of its own** (`rusty-s03-test`) on a **file port**, so the PDF lands in
   a file with a name that is known and the spooler asks nothing. The printer of Windows is
   never touched;
4. makes a small PDF of one A4 page, with a correct table of offsets;
5. prints it with **two copies**, one side, in colour, on A4;
6. checks that the PDF came out and that it starts with `%PDF`;
7. removes the printer of the test and the port again.

## What a good run looks like

```text
the printers are: Microsoft Print to PDF, ...
the driver is there: Microsoft Print To PDF
the port is there: C:\rusty-s03\result\printed\printed.pdf
the printer 'rusty-s03-test' was made on the file port
the printer to print to is now: rusty-s03-test
the print starts: two copies, one side, in colour, on A4
printed
printer:  rusty-s03-test
options:  2 copies, simplex, color, paper=A4, portrait
the PDF that came out: 12345 bytes, first bytes: 25 50 44 46 2D 31 2E 34
the PDF has 2 pages. Two copies of one page would give two.
the result is: PASSED
```

## When it fails

| What the report says | What it means | What to do |
|---|---|---|
| `SumatraPDF was not found` | the program is not there | put `SumatraPDF.exe` next to `rusty-cli.exe` |
| `the driver 'Microsoft Print To PDF' is not installed` | the driver of Windows is missing | turn the feature on, or give another driver |
| `the port is NOT in the list of the ports` | the port could not be made | run as administrator |
| `the printer could not be made` | the printer could not be made | run as administrator, and look at the message |
| `NO PDF came out` | the print did not work | look at the line of the command line in the report |
| `the PDF does not start with %PDF` | something else was written | the same |
| `the file is not a PDF` and the report shows another magic | the file port wrote something else | look at the file by hand |

The number of pages is an **observation**, not the pass mark. The copies go into the DEVMODE
of the printer, so it is the driver that decides whether they come out. A run that gives one
page and says so is still a PASSED run of the backend; the copies on a real printer are a
separate test.

## SumatraPDF

SumatraPDF is not in the package, because it is GPLv3 and this project is Apache-2.0. The
test fetches it itself from the site of the author and checks the hash of the file before
it uses it, so a fresh copy of the package works without any step.

If the machine has no internet, put `SumatraPDF.exe` next to `rusty-cli.exe`, or give the
path with `-Sumatra`.

## The papers and the duplex of the printers

The list of the printers of the machine came back with no papers and no duplex for every
printer, even for the EPSON printers that really have a duplex. So the reading of the
settings of the printers was not working, and it was fixed to ask the printer itself, with
`DeviceCapabilities`.

To see what the machine really says, without changing anything:

```text
diagnose-printers.cmd
```

This writes `printer-info.txt` in the result folder. It reads the printers from four
places: `Get-Printer`, `Get-PrintConfiguration`, `Win32_Printer` and the print system
itself. The answer that is wanted is in the last one.

## The duplex

The duplex is not tested here, because the *Microsoft Print To PDF* printer cannot print on both
sides, and the backend takes the duplex of the printer over the duplex that was asked for.

To try it on a printer that really has it, give the name of the printer:

```text
run-s03.cmd -RealPrinter "EPSON L3210 Series"
```

This puts **real paper** on the printer, so it is off by default. The print is sent with
`--sides duplexlong`; look at the paper that comes out and write the answer in the report:

```text
  DUPLEX-RESULT: printed on both sides
```
