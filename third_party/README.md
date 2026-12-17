# Third party programs

rusty-printer does not ship any third party program. The server **calls** SumatraPDF as a
separate process; it is not linked into it and it is not redistributed here.

## SumatraPDF

- What it is: a PDF reader that can print from the command line, without a dialog.
- Why it is used: the server has to print a PDF on a printer that Windows knows, with a paper
  size, a colour mode and a duplex that it decides itself. SumatraPDF takes all of that on the
  command line.
- License: **GPLv3**. It is a separate program that is run as a child process, so it is not part
  of the distribution of this project. The license of SumatraPDF comes with the program itself.
  The command line of `SumatraPDF.exe` is what this project uses, and that interface is not
  covered by the license of the program.
- The binary is **not** committed to this repository. The decision of the human about whether to
  redistribute it is still open.

### How to get it

1. Download the portable version from <https://www.sumatrapdfreader.org/download-free-pdf-viewer>.
   The **portable** version is the one to take: it is one file and it does not touch the machine.
2. Put `SumatraPDF.exe` next to `rusty-server.exe`, or put the folder of it on the `PATH`.
3. Or point the server at it with the environment variable `RUSTY_SUMATRA`:

```text
set RUSTY_SUMATRA=D:\Tools\SumatraPDF\SumatraPDF.exe
```

### How it is called

```text
SumatraPDF.exe -print-to "<printer>" -print-settings "<settings>" -silent <document>
```

The settings are the tokens of the SumatraPDF documentation:

| What the client asked for | Token |
|---|---|
| two copies | `2x` |
| one side | `simplex` |
| two sides, long edge | `duplexlong` |
| two sides, short edge | `duplexshort` |
| in colour | `color` |
| in grey | `monochrome` |
| paper A4 | `paper=A4` |
| paper Letter | `paper=letter` |
| upright | `portrait` |
| turned | `landscape` |
| scaled onto the paper | `fit` |

The list of the printers, the papers they have and whether they can print on both sides come
from Windows itself, through PowerShell. See `crates/rusty-server/src/backend/powershell.rs`.

### The list of the printers of SumatraPDF

SumatraPDF has a list of its own:

```text
SumatraPDF.exe -list-printers
```

It gives the printers, the papers and the trays with the names that SumatraPDF wants, so it is
the way to find out how a paper is called for a certain printer.
