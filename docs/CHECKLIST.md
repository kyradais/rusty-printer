# The checklist of what has been reached

This is the end of the round of the tests on real Windows. It says what works, what was
proven on a real machine, and what is still open.

**The last run says `the result is: PASSED`** on the client, on a second Windows machine, over
a real network.

Date: 2026-12-17.

---

## The short version

| step | what it is | state |
|---|---|---|
| S00 | the workspace | **DONE** |
| S01 | the IPP codec | **DONE**, parked |
| S02 | the loopback IPP spike | **CLOSED**, the path did not survive |
| S02b | the Plan C spike | **PASSED** |
| S03 | the print backend, SumatraPDF | **DONE**, proven on Windows |
| S04 | the server core, TLS, pairing | **DONE**, proven on Windows |
| S05 | the job queue and the workers | **DONE**, proven on Windows |
| **S06** | **the client core: discover, pair, upload** | **DONE and PASSED on two machines** |
| S07 | the client service, the spool watcher, the printer install | **CODE DONE, green.** The acceptance on a real Windows is open |
| S08 | the events, the notifications, the cancel | PROPOSED |
| S09 | the server tray and the admin UI | PROPOSED |
| S10 | the client tray | PROPOSED |
| S11 | the installers and the autostart | PROPOSED |
| S12 | the test matrix and the docs | PROPOSED |

**What the whole thing does now:** an application on one PC sends a PDF to a printer that is
on another PC, without a driver of that printer on the first PC. The trust is a certificate
that is pinned on the client, and the pairing is a PIN that is only on the server as a hash.

---

## What was proven on a real Windows machine

### The print itself

- The SumatraPDF backend really prints. The file that came out is 601628 bytes, the header is
  `%PDF-1.7` and the producer is `Microsoft: Print To PDF`.
- Two copies of one page make two pages.
- The tokens of SumatraPDF were checked against the source of SumatraPDF 3.6.1: the number of
  copies is `3x` and not `copies=3`, the duplex is `duplexlong` and `duplexshort`, and `fit` is
  always sent, so a document is scaled onto the paper and never cropped.

### The server

- The server answers over HTTPS with a certificate that it makes for itself.
- A wrong PIN is 401. After five tries the address is locked out and the answer is 429, and
  the right PIN is still 429 while the lock is on.
- The right PIN gives a token, and the token works on `/profiles`.
- A token that was taken away is 401.
- A body that is not a PDF is 415. An option that is not known is 400.
- A job of another client is 403.
- The jobs of one profile print in the order they came in, and two profiles print at the same
  time.
- A printer that is not there leaves the job `queued` with a growing wait.
- The server is killed and started again and the waiting jobs are still there.
- The jobs are on the disk: the document of a job that was canceled is still there.

### The client, on a second machine

This is the last round of the tests, and it is the one that was asked for.

| what | how it is shown in the report |
|---|---|
| the pairing over the network | `the client is paired with the server` |
| the pinning of the certificate | the fingerprint `66b3ca27…` is the same on both machines |
| the token is written down | the file of the configuration holds it |
| the profiles are read | `044c65ca… PC1 Test unknown`, and the id came from the server |
| a document that is not a PDF | refused before it goes out to the network |
| a wrong PIN | `401 {"error":"the PIN is wrong"}` |
| the sending | `the job 1 is accepted and it is number 1 in the line` |
| the print | `printed.pdf`, 601628 bytes, `%PDF-1.7`, `Microsoft: Print To PDF` |
| the state of the job | `printing`, and then `done` |
| a certificate that is not the one that is pinned | refused |
| the firewall of PC1 | `pc1.cmd` makes the two rules itself |

**The result of the last run: `the result is: PASSED`.**

---

## What was proven on the code, not on a machine

223 tests of the workspace are green, `cargo fmt --all -- --check` is clean, and
`cargo clippy --workspace --all-targets -- -D warnings` is clean.

The tests of the client that matter most:

- `the_client_finds_the_server_that_is_given_by_its_own_address` — the datagram of the
  discovery goes to one server and not as a broadcast.
- `the_client_finds_the_server_on_an_address_that_is_given_by_hand` — an address that is given
  by hand is used as well as the global broadcast address.
- `the_client_finds_the_server_on_the_network` — the server is found on the loopback.
- `the_client_refuses_a_server_whose_certificate_is_not_the_one_that_is_pinned`.
- `a_wrong_pin_does_not_pair_the_client`.
- `a_job_of_a_printer_that_is_not_there_can_be_cancelled_after_a_few_tries`.

---

## What is still open, and why

### The discovery does not work between two networks

The address of PC1 was `19.77.27.119`. That is a public address of a tunnel, so the two
machines were not in the same network.

**A broadcast datagram of UDP does not go out of the network of the machine.** It is not a
setting and not a bug: no configuration makes it cross a router. The client tries the global
broadcast address, the loopback, and the address of PC1 as a unicast probe, and all three
found nothing, because the port of UDP 47632 is closed on the way out of the network.

**What works anyway:** the pairing, the sending, the state of the job and the print all go over
HTTPS, and that crosses the networks. That is how the print on PC1 happened.

**To prove the discovery**, the two PCs have to be in the same network, and the port of UDP
47632 has to be open on the router between them.

### The duplex is not proven

Every printer of the test machine answers 0 for the duplex, and the `Fax` answers -1, so the
driver of those printers reports one way of printing. Whether the printer can print on both
sides on its own is a fact about the printer and not about the driver, so the software cannot
answer it. A run on a printer that reports a duplex would close this.

### The printer that is in the office

The test uses the *Microsoft Print To PDF* driver on a file port, because that is the one
printer whose result can be looked at afterwards. The EPSON printers of the machine answer,
and they are seen by the server, but no document was sent to them in these runs.

---

## The things that were learned the hard way

These are in the code and in the scripts now, so they do not have to be learned again.

1. **A cancel that comes while the worker is printing gives 409.** The client retries the 409
   sixty times with a pause of half a second, about half a minute in all.
2. **`Get-Content` of an empty file gives `$null`, and `.Trim()` on it stops the script.** The
   check for `$null` comes before the use.
3. **PowerShell 5.1 wraps what a program writes on its error stream into an error record.**
   `Start-Process` with the redirection to files is used instead of the call with `2>`.
4. **The PIN was written down in three places.** It was in `pc1-info.txt`, it was in the
   arguments of the client in the report, and it was shown on the screen. Now it is in none of
   them: it is asked for with `Read-Host -AsSecureString`, the arguments of the client are
   masked, and it is not in the file of the information.
5. **The token of the client was in the report.** It is masked now, because a report gets
   mailed around.
6. **The whole answer of `rusty-cli printers --json` is a wall of paper sizes.** Only the names
   and the ports are said now.
7. **The script of PC1 has to run as administrator** for the printer port and for the firewall.
   It says so when it is not.

---

## The packages

| what | where | sha256 |
|---|---|---|
| the run on one machine | `/home/ubuntu/azalea-projects/s06-client.zip` | `2cba32fdda05016602cff70fc30dbcf520af0690c72d02dc81ad8f56776fd965` |
| the run over two machines | `/home/ubuntu/azalea-projects/s06-two-pc.zip` | `7e3121c18bca2aa23560b366bc9dac0f0d3b541748e3f6e3c7e31088c166c40d` |

The package of two machines has the two machines in two folders, `PC1-SERVER\` and
`PC2-CLIENT\`, so the files of one machine are never in the folder of the other one.

---

## What is next

**S07 is written and green.** The watcher of the spool folder, the uploader, the installer of
the printer, the registration of the Windows service, and the command line of BLUEPRINT §5.6
are all there, with 8 end-to-end tests against a real server of the product.

**What is still open is the acceptance on a real Windows**, and it is the thing that decides
whether the step is done:

- the printer appears in *Devices and Printers*,
- a print from Word and from a browser on **Win10 and Win11** arrives on the server,
- two profiles at the same time write into two different folders, and each document reaches
  its own profile,
- the service starts by itself after a restart,
- the removal takes the printer and the port away, and leaves the printers of the user alone.

After that, the step after is **S08 — the events**: the stream that says `waiting #3 → #2 → #1
→ printing → done` for a job that is behind two others, and the cancel from the client.

Until the acceptance of S07 is done, what works today is the **command line**:
`rusty-client cli send --server kasir --profile <id> document.pdf` from the machine of the
user, and the document comes out of the printer of the server.
