# The manual test of the queue and the jobs of the server (S05)

This is the test that BLUEPRINT S05 asks for: the server really takes a job, puts it in the
line of its profile, and really prints it, on a real Windows machine, through SumatraPDF.

## What it needs

1. **`rusty-server.exe`** — next to `run-s05.cmd`. It is the server binary, built for Windows.
2. **`rusty-cli.exe`** — next to `rusty-server.exe`. It is only used to list the printers of
   the machine, so the report says what the machine has.
3. **`curl.exe`** — it comes with Windows 10 and later, so there is nothing to install. The
   test talks to the server with it, and not with `System.Net.Http`, because `System.Net.Http`
   of Windows PowerShell 5.1 goes through the proxy of the machine and fails on a call to
   `127.0.0.1`, and because it does not say what went wrong with the TLS when a call fails.
4. **`SumatraPDF.exe`** — next to `rusty-server.exe`, or given with `-Sumatra`. It is **not**
   in this package, because it is GPLv3 and the conditions of that license are not ours to
   settle. Download the **portable** version (a zip of one file, it does not touch the
   machine):

   ```text
   https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip
   ```

   Unzip it and put `SumatraPDF-3.6.1-64.exe` next to `rusty-server.exe`, renamed to
   `SumatraPDF.exe`. Or leave it where it is and give the path:

   ```text
   run-s05.cmd -Sumatra "D:\Tools\SumatraPDF-3.6.1-64.exe"
   ```

   The sha256 of the file of version 3.6.1 64-bit that was used here is
   `719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`.

   **The test fetches it itself** when it is not next to the script, and it checks the hash of
   the file before it uses it. So a fresh copy of the package works with no step at all, as
   long as the machine has internet.

## How to run it

Unzip the package somewhere, put `SumatraPDF.exe` next to `rusty-server.exe`, and run
`run-s05.cmd` **as administrator** (the printer port has to be made, and that needs
administrator rights).

The result is written to `C:\rusty-s05\result\`:

| File | What it is |
|---|---|
| `report.txt` | the whole run, written as it goes |
| `server.log`, `server.err` | what the server said |
| `server2.log`, `server2.err` | what the server said after the restart |
| `test.pdf` | the document that is sent |
| `printed/printed.pdf` | the PDF that came out of the printer |

Zip the folder `result` and send it back.

## What it does

1. asks the machine what it is;
2. makes a **printer of its own** (`rusty-s05-test`) on a **file port**, so the PDF lands in
   a file with a name that is known and the spooler asks nothing. The printers of Windows are
   never touched;
3. makes a small PDF of one A4 page, with a correct table of offsets;
4. sets the PIN of the server and makes **two profiles**: one on the printer of the test, and
   one on a printer that is not there;
5. starts the server and reads the fingerprint of its certificate;
6. **pins** that certificate: the client of the test refuses every certificate whose
   fingerprint is not the one that was read from the disk, so the test proves the pinning and
   not only that a connection works;
7. pairs with the PIN, reads the profiles, and sends **two jobs** to the first profile with
   the options in the `X-Options` header;
8. waits for the two jobs and reads their state and the options that were really used;
9. checks that the PDF came out and that it starts with `%PDF`;
10. checks that the jobs were printed **in the order they came in**;
11. sends a job to the profile whose printer is **not there**, and checks that it stays
    `queued` and is **not lost**, and then cancels it;
12. **stops the server and starts it again**, and checks that the certificate is kept (so the
    clients keep trusting the server) and that the job of before the restart is still there;
13. checks the three things that must fail: a body that is not a PDF (`415`), an option that
    is not known (`400`), and a call without a token (`401`).

## What a good run looks like

```text
the driver is there: Microsoft Print To PDF
the port is there: C:\rusty-s05\result\printed\printed.pdf
the printer 'rusty-s05-test' was made on the file port
the id of the profile is 1f2e3d...
the fingerprint of the certificate is 3755cc83...
the info of the server: 200 {"server_id":"...","name":"rusty-printer",...}
the fingerprint in the answer is the same as the one of the file. The pinning works.
the pairing: 201 {"client_id":"...","token":"..."}
the first job: 202 {"job_id":1,"position":1}
the options the server will really use: {"copies":2,"sides":"duplexlong",...}
the second job: 202 {"job_id":2,"position":2}
the first job is done. The options that were really used: ...
the PDF that came out: 12345 bytes, first bytes: %PDF
the file is a PDF.
the jobs were printed in the order they came in.
the job is queued, and it was not lost
the job after the cancelling: canceled
the fingerprint after the restart is 3755cc83...
the certificate is kept, so the clients keep trusting the server.
the first job after the restart: 200 done
a body that is not a PDF: 415
an option that is not known: 400
a call without a token: 401
the result is: PASSED
```

## When it fails

| What the report says | What it means | What to do |
|---|---|---|
| `SumatraPDF could not be found` | the program is not there and could not be fetched | put `SumatraPDF.exe` next to `rusty-server.exe`, or give the path with `-Sumatra` |
| `the driver 'Microsoft Print To PDF' is not installed` | the driver of Windows is missing | turn the feature on, or install the printer driver of Microsoft |
| `the port is NOT in the list of the ports` | the port could not be made | run as administrator |
| `the printer could not be made` | the printer could not be made | run as administrator, and look at the message |
| `the certificate of the server did not appear` | the server did not start | look at `server.err` in the result folder |
| `the pairing did not work` | the PIN is not the one of the server | look at `server.err`, and check the PIN with `-Pin` |
| `the job is queued` and it stays that way | the printer is not on the machine, or SumatraPDF is not there | look at the reason of the job in the report, and at `server.log` |
| `the job failed` | the print did not work | look at the reason in the report, and at `server.log` |
| `NO PDF came out` | the print did not work | the same |
| `the fingerprint in the answer is ... and the file says ...` | the certificate on the disk is not the one the server uses | look at `server.log`; the data folder may be from an older run |
| `the call failed: ...` | the call to the server did not get through | the details of the TLS are in the report; the usual cause is a proxy of the machine, and the client already says that it does not use one |
| `the header X-Options is not right: key must be a string` | the JSON of the options lost its marks | the headers have to go into a file (`-H "@file"`), because PowerShell takes the marks out of an argument of a program of the machine |
| `curl.exe is not on the machine` | curl is not there | Windows 10 and later have it in `C:\Windows\System32\curl.exe` |

## The options that are used

The test sends two copies, on both sides, in colour, on A4, upright:

```json
{"copies":2,"sides":"duplexlong","color":"color","media":"a4","orientation":"portrait"}
```

The server answers with the options it will **really** use, in the header `X-Applied-Options`,
and stores them with the job. The *Microsoft Print To PDF* printer cannot print on both sides,
so the duplex of the server is normally turned off and the answer says so:

```text
the printer cannot print on both sides, so it is printed on one side
```

That is not a fault. It is the supervisor doing its work: the printer wins over the request.

## The manual run, step by step

This is the same test without the script, for when something goes wrong and the report is not
enough. Every step is one command.

### 1. Make the folder and the printer

```powershell
mkdir C:\rusty-s05 -Force
mkdir C:\rusty-s05\result\printed -Force

# The port of the test.
Add-PrinterPort -Name "C:\rusty-s05\result\printed\printed.pdf"

# The printer of the test.
Add-Printer -Name "rusty-s05-test" -DriverName "Microsoft Print To PDF" `
    -PortName "C:\rusty-s05\result\printed\printed.pdf"
```

### 2. Set the PIN and make the profiles

```powershell
cd C:\rusty-s05
.\rusty-server.exe pin set 246810 --data-dir C:\rusty-s05\data
.\rusty-server.exe profile add --name "Kasir" --printer "rusty-s05-test" --data-dir C:\rusty-s05\data
.\rusty-server.exe profile add --name "Offline" --printer "no-such-printer" --data-dir C:\rusty-s05\data
.\rusty-server.exe profile list --data-dir C:\rusty-s05\data
```

Write down the two ids. They are in the answer of `profile add`.

### 3. Start the server

```powershell
$env:RUSTY_SUMATRA = "C:\rusty-s05\SumatraPDF.exe"
.\rusty-server.exe serve --data-dir C:\rusty-s05\data
```

It prints the fingerprint of the certificate:

```text
the server listens on 0.0.0.0:47631
the certificate: 3755cc83f7653e17a26b19b4948bb83e758dbee136f9049bd05999f94dc470a0
```

### 4. Pair and send a job

Open a **second** PowerShell window. The certificate of the server is self-signed, so the
call has to name it. The certificate of the server is the only one that is trusted, so this
is the pinning and not "everything is accepted":

```powershell
$cert = "C:\rusty-s05\data\tls\cert.pem"

# The certificate of the server is the only one that is trusted, and the proxy is not used.
$curl = "curl.exe --silent --noproxy 127.0.0.1 --cacert $cert"

# The body of the pairing goes into a file too, for the same reason: PowerShell takes the
# marks out of an argument of a program of the machine.
$pair = '{"pin":"246810","client_name":"manual"}'
Set-Content -Path "$env:TEMP\rusty-pair.json" -Value $pair -Encoding ASCII

$answer = & $curl -X POST -H "content-type: application/json" `
    --data-binary "@$env:TEMP\rusty-pair.json" "https://127.0.0.1:47631/api/v1/pair"
$answer
$token = ($answer | ConvertFrom-Json).token
```

### 5. Send a job

```powershell
$cert = "C:\rusty-s05\data\tls\cert.pem"
$curl = "curl.exe --silent --noproxy 127.0.0.1 --cacert $cert"

# The headers go into a file, and not as arguments.
#
# Windows PowerShell 5.1 takes the marks of a program of the machine out of an argument, so
# '{"copies":2}' would come to the server as '{copies:2}' and the server would refuse it with
# "key must be a string". A file has no such a thing.
("authorization: Bearer " + $token),
"x-doc-name: test.pdf",
'x-options: {"copies":2,"sides":"duplexlong","media":"a4"}' |
    Set-Content -Path "$env:TEMP\rusty-headers.txt" -Encoding ASCII

& $curl -X POST `
    -H "@$env:TEMP\rusty-headers.txt" `
    --data-binary "@C:\rusty-s05\test.pdf" `
    -D - `
    "https://127.0.0.1:47631/api/v1/profiles/<the id of Kasir>/jobs"
```

The `-D -` makes curl print the headers of the answer, so the header `X-Applied-Options` is
visible too.

The answer is `202 Accepted` with `{"job_id":1,"position":1}`, and the header
`X-Applied-Options` says what the server will really use.

### 6. Watch the job

```powershell
Start-Sleep -Seconds 5
& $curl -H ("authorization: Bearer " + $token) "https://127.0.0.1:47631/api/v1/jobs/1"
```

The state goes `queued` → `printing` → `done`.

### 7. Look at the PDF

```powershell
Get-Item C:\rusty-s05\result\printed\printed.pdf
```

### 8. Clean up

```powershell
Remove-Printer -Name "rusty-s05-test"
Remove-PrinterPort -Name "C:\rusty-s05\result\printed\printed.pdf"
```

## SumatraPDF

SumatraPDF is not in the package, because it is GPLv3 and this project is Apache-2.0. The
test fetches it itself from the site of the author and checks the hash of the file before it
uses it, so a fresh copy of the package works without any step.

If the machine has no internet, put `SumatraPDF.exe` next to `rusty-server.exe`, or give the
path with `-Sumatra`.
