# The manual test of the client core (S06): discover, pair, send

This is the test that BLUEPRINT S06 asks for: the client of the product really finds the
server, really pairs with it, really pins the fingerprint of its certificate, and really sends
a document that comes out of a printer, on a real Windows machine.

## What it needs

1. **`rusty-server.exe`** — next to `run-s06.cmd`. It is the server binary, built for Windows.
2. **`rusty-client.exe`** — next to `rusty-server.exe`. It is the client binary, built for
   Windows. This is the thing that is being tested.
3. **`rusty-cli.exe`** — next to `rusty-server.exe`. It is only used to list the printers of
   the machine, so the report says what the machine has.
4. **`curl.exe`** — it comes with Windows 10 and later, so there is nothing to install. **The
   test does not use it**: the client of the product does the HTTPS itself, in Rust, so there
   is no proxy of the machine in the way and no quote of PowerShell 5.1 to be lost. The
   package of S05 uses `curl.exe` because that test talks to the API by hand.
5. **`SumatraPDF.exe`** — next to `rusty-server.exe`, or given with `-Sumatra`. It is **not**
   in this package, because it is GPLv3 and the conditions of that license are not ours to
   settle. Download the **portable** version (a zip of one file, it does not touch the
   machine):

   ```text
   https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip
   ```

   Unzip it and put `SumatraPDF-3.6.1-64.exe` next to `rusty-server.exe`, renamed to
   `SumatraPDF.exe`. Or leave it where it is and give the path:

   ```text
   run-s06.cmd -Sumatra "D:\Tools\SumatraPDF-3.6.1-64.exe"
   ```

   The sha256 of the file of version 3.6.1 64-bit that was used here is
   `719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`.

   **The test fetches it itself** when it is not next to the script, and it checks the hash of
   the file before it uses it. So a fresh copy of the package works with no step at all, as
   long as the machine has internet.

## How to run it

Unzip the package somewhere, put `SumatraPDF.exe` next to `rusty-server.exe`, and run
`run-s06.cmd` **as administrator** (the printer port has to be made, and that needs
administrator rights).

The result is written to `C:\rusty-s06\result\`:

| File | What it is |
|---|---|
| `report.txt` | the whole run, written as it goes |
| `server.log`, `server.err` | what the server said |
| `test.pdf` | the document that is sent |
| `printed/printed.pdf` | the PDF that came out of the printer |
| `client-*.out`, `client-*.err` | what the client said, for each call |

Zip the folder `result` and send it back.

**The file of the configuration of the client** is `%ProgramData%\rusty-printer\client.toml`.
The test moves the file that is there out of the way before it starts, and it does not put it
back at the end, so a real client on the machine is not touched. If you want to keep the file
of the test, give it a folder of its own:

```text
run-s06.cmd -ClientConfig "C:\rusty-s06\client.toml"
```

## What it does

1. Says what the machine is and what printers it has.
2. Makes the printer of the test on a **file port**, so the PDF lands in a file with a name
   that is known and the spooler asks nothing. **The printers of Windows are never touched.**
3. Starts the real server over HTTPS, with its own certificate, and sets the PIN.
4. **The client looks for the server on the network** with the datagram of UDP. The server
   answers with its identity and its name, and nothing else.
5. **The client pairs** with the PIN, and the fingerprint of the certificate of the server is
   written down in the configuration of the client. The test reads the file back and says
   whether the fingerprint and the token are in it.
6. **The client reads the profiles** and the test says whether the profile of the test is
   among them.
7. **The client is given a document that is not a PDF**, and it has to refuse it before it
   goes out to the network.
8. **The client pairs with a wrong PIN**, and it has to refuse it.
9. **The client sends the document** with two copies, and the test waits for the PDF to come
   out of the printer and says how big it is and that it starts with `%PDF`.
10. **The client reads the state of the job**, and it has to be `done`.
11. **The client sends a job to a printer that is not there and cancels it.** The job has to
    be `canceled`, and the document of the job must not be lost.
12. **The fingerprint in the configuration is changed**, and the client has to refuse the
    server whose certificate is not the one that is pinned. This is the pinning, and it is the
    heart of the trust of the client.
13. Says what the server and the client said on their error streams.
14. Removes the printer and the port of the test, and stops the server.

The last line of `report.txt` is `the result is: PASSED` or `the result is: FAILED`.

## What it does not test

- Two machines. The server and the client run on the same machine, so the discovery goes over
  the loopback and the certificate of the server is the certificate of the loopback. The
  discovery over a real network and a server on another machine are still open, and they need
  a second Windows machine.
- The printers of Windows. The printer of the test is on a file port, so nothing of the
  printers of the user is touched.
