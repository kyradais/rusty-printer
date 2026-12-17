# S06 on two machines: the server on one PC, the client on the other

This is the test that is still open from S06: the client and the server on **two different
Windows machines**, over the real network.

On the first PC the server runs and the printer of the office is on it. On the second PC the
client runs, it finds the server over the network, it pairs with it, and it sends a document
that is really printed on the first PC.

The two PCs are in two folders of this package, so the files of one machine are never in the
folder of the other one:

```text
PC1-SERVER\
    rusty-server.exe      the server
    rusty-cli.exe         only to list the printers of PC1
    SumatraPDF.exe        the backend of the print (see below)
    pc1.cmd               the run of PC1, all in one
    README-PC1.md         this page, for PC1

PC2-CLIENT\
    rusty-client.exe      the client
    pc2.cmd               the run of PC2, all in one
    README-PC2.md         this page, for PC2

README-TWO-PC.md          this page
```

---

## Before you start

### 1. The two PCs have to see each other

The client finds the server with a datagram of UDP on the port **47632**, and it talks to the
server over HTTPS on the port **47631**.

Check on both PCs that the port is open. On PC1, as administrator:

```text
netsh advfirewall firewall add rule name="rusty-printer server" dir=in action=allow protocol=TCP localport=47631
netsh advfirewall firewall add rule name="rusty-printer discovery" dir=in action=allow protocol=UDP localport=47632
```

And the client on PC2 only needs the port out, which is open by default.

**The firewall of the network between the two PCs matters too.** A router that has the
"client isolation" or the "AP isolation" on refuses the datagram of UDP between two machines
that are both wireless. When the discovery finds nothing, that is the first thing to look at.

### 2. The address of PC1

On PC1:

```text
ipconfig
```

Write down the IPv4 address of PC1 on the network that both PCs are on. It is something like
`192.168.1.10`. **It is not `127.0.0.1`** — that is the machine itself, and PC2 is not PC1.

### 3. The PIN

The PIN is the same on both machines and it is six digits. Pick one, for example `246810`.

**The PIN is never written down and never logged.** It is only in the database of the server,
as a hash.

### 4. SumatraPDF on PC1

The print goes through SumatraPDF, so PC1 needs it. It is **not** in this package, because it
is GPLv3 and the conditions of that license are not ours to settle. Download the **portable**
version (a zip of one file, it does not touch the machine):

```text
https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip
```

Unzip it and put `SumatraPDF-3.6.1-64.exe` in `PC1-SERVER\`, renamed to `SumatraPDF.exe`.

The sha256 of the file of version 3.6.1 64-bit that was used here is
`719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`.

### 5. A printer on PC1

The printer that the client uses is a printer **of PC1**. Any printer of PC1 works, and it
does not have to be a physical one: *Microsoft Print To PDF* on a file port is enough, and it
is the easiest way to see that the document really came out.

**The printers of Windows are never touched by the test.** When the test makes a printer of
its own, it makes it on a file port with a name of its own, and it removes it again at the
end. A printer of the machine of the user is never touched.

---

## The order of the run

1. **PC1** — `pc1.cmd`. It sets the PIN, makes a printer, makes a profile, and starts the
   server. It writes down the address of PC1 and the id of the profile in
   `PC1-SERVER\result\pc1-info.txt`.
2. **PC2** — `pc2.cmd`. It finds the server, pairs with it, sends a document, and waits for
   the job to be done. It writes everything in `PC2-CLIENT\result\`.
3. **PC1** — look at `PC1-SERVER\result\printed\`. The PDF is there.

**The order matters:** the server of PC1 has to be running before the client of PC2 starts,
because the pairing and the sending happen over the network.

## What is automatic, and what a person gives

| thing | how |
|---|---|
| SumatraPDF | **automatic.** It is downloaded by PC1, and the sha256 of the file is checked. Put `SumatraPDF.exe` next to `pc1.cmd` and the download is skipped. |
| the printer of the test | **automatic.** It is made on a file port, and it is removed at the end. The printers of Windows are not touched. |
| the profile | **automatic.** PC1 makes it, and PC2 reads the id of it from the server. |
| the address of PC1 | **automatic.** PC2 takes it from the answer of the discovery. |
| the port of the API and the port of the discovery | **automatic.** They are the same on both machines. |
| the fingerprint of the certificate | **automatic.** The pairing writes it down in the file of the configuration. |
| the document to print | **automatic.** It is made by PC2 when it is not there. |
| **the PIN** | **a person gives it, on both machines.** It is the trust of the pairing, so it is not written down and not read out of a file. |

So the whole run is two commands, and two PINs:

```text
:: PC1
pc1.cmd

:: PC2
pc2.cmd
```

On PC2 only the PIN is asked for, when the discovery works.

---

## PC1 — the server

The whole run is one command. As administrator, in `PC1-SERVER\`:

```text
pc1.cmd
```

It asks for two things:

- the PIN (six digits),
- the address of PC1 on the network, for the file of the information. It guesses it, and it
  is right to accept it.

The result is in `PC1-SERVER\result\`:

| file | what it is |
|---|---|
| `pc1-info.txt` | the address of PC1, the id of the profile, the fingerprint of the certificate |
| `report.txt` | the whole run, written as it goes |
| `server.log`, `server.err` | what the server said |
| `printed\printed.pdf` | the PDF that came out of the printer |
| `client-*.out`, `client-*.err` | what the client of PC1 said, for each call |

The last line of `report.txt` is `the result is: PASSED` or `the result is: FAILED`.

## PC2 — the client

The whole run is one command, in `PC2-CLIENT\`:

```text
pc2.cmd
```

It asks for:

- the address of PC1 (the IPv4 of `ipconfig` on PC1),
- the PIN (the same one as PC1),
- the id of the profile (it is in `pc1-info.txt` on PC1; the script can take it as an
  argument, so you can copy it over).

The result is in `PC2-CLIENT\result\`:

| file | what it is |
|---|---|
| `report.txt` | the whole run, written as it goes |
| `client-*.out`, `client-*.err` | what the client said, for each call |
| `client.toml` | the configuration of the client, with the fingerprint and the token |

The last line of `report.txt` is `the result is: PASSED` or `the result is: FAILED`.

---

## The commands of both PCs, one by one

When something goes wrong, run the steps by hand. These are the exact commands.

### PC1 — the server

```text
:: the PIN of the server
rusty-server.exe pin set 246810 --data-dir C:\rusty-pc1\data

:: the printer of the test, on a file port. The printers of Windows are not touched.
:: as administrator:
Add-PrinterPort -Name "C:\rusty-pc1\result\printed\printed.pdf"
Add-Printer -Name "rusty-pc1-test" -DriverName "Microsoft Print To PDF" -PortName "C:\rusty-pc1\result\printed\printed.pdf"

:: the profile that points at that printer
rusty-server.exe profile add --name "PC1 Test" --printer "rusty-pc1-test" --data-dir C:\rusty-pc1\data

:: the server, on the port of the API and on the port of the discovery
rusty-server.exe serve --data-dir C:\rusty-pc1\data --port 47631 --discovery-port 47632

:: the printers of the machine, to check the name of the printer
rusty-cli.exe printers --json
```

### PC2 — the client

```text
:: the client looks for the servers on the network.
:: The global broadcast address is refused by a lot of the routers, so the broadcast
:: address of the network of the machine is given by hand as well.
rusty-client.exe discover --broadcast 192.168.1.255

:: the client pairs with the server and pins the fingerprint of its certificate.
:: The address of PC1 is the one of ipconfig on PC1, and not 127.0.0.1.
rusty-client.exe pair --server kasir --address 192.168.1.10 --pin 246810

:: the servers the client knows
rusty-client.exe servers

:: the profiles of the server
rusty-client.exe profiles --server kasir

:: the client sends the document. The id of the profile is the one of PC1.
rusty-client.exe send --server kasir --profile <id> --copies 2 C:\rusty-pc2\test.pdf

:: the state of the job
rusty-client.exe job --server kasir --id 1

:: the cancel of a job
rusty-client.exe cancel --server kasir --id 2
```

The file of the configuration of the client is `%ProgramData%\rusty-printer\client.toml`. It
holds the token and the fingerprint, so it is for the service account only.

---

## What the run proves

| what | how it is checked |
|---|---|
| the discovery over a real network | the client finds the server of PC1, and the answer holds nothing but the identity, the name and the port |
| the pinning of the certificate | the fingerprint of PC1 and the one in `client.toml` are the same |
| the pairing over the network | the token is written down, and the calls with it work |
| the print over the network | the PDF comes out of the printer of PC1, and it is a PDF |
| the state of the job | the job goes `queued` and then `done` |
| the cancel | a job of a printer that is not there can be canceled |
| the refusals | a document that is not a PDF, a wrong PIN and a server whose certificate is not the one that is pinned are all refused |

---

## When it does not work

**"no server was found on the network"**

**The discovery only works when the two PCs are in the same network.** A broadcast datagram
does not go out of the network of the machine, so when the two PCs are in two different
networks — two offices, two routers, one of them behind a VPN — the discovery cannot work,
and no setting makes it work. It is not a bug.

The run goes on anyway, because the address of PC1 is enough for everything else:

- the pairing, the sending and the state of the job all go over HTTPS, and that crosses
  the networks.
- `pc2.cmd` gives the address of PC1 to the discovery as well, so the datagram goes to that
  one server and not as a broadcast. That works when the port of UDP 47632 of PC1 is open
  on the router.

The other things to look at:

- The server of PC1 is not running? Check `PC1-SERVER\result\server.log`.
- The firewall of PC1? `pc1.cmd` makes the two rules itself when it runs as administrator.
  When it does not, the rules have to be made by hand, see above.
- The router isolates the two machines from each other? That is the thing that stops a
  datagram of UDP between two wireless machines.

**The address of PC1 is a public one, like `19.77.27.119`**

That is the address of a tunnel or of a router, and not the address of the network of the
office. The other PC can reach it over HTTPS — that is how the print worked — but the
port of UDP 47632 of it is often closed on the way. `pc1.cmd` asks for the address and
shows the private one of the machine first, when there is one.

**"the pairing fails"**

- The PIN is not the same on both machines?
- The address is `127.0.0.1`? That is PC2 itself. The address of PC1 has to be the one of
  `ipconfig` on PC1.
- The server of PC1 has no PIN? `rusty-server.exe info --data-dir C:\rusty-pc1\data` says
  whether a client can pair.

**"the certificate of the server has the fingerprint … and the one that is pinned is …"**

That means the certificate of the server is not the one that was pinned. It happens when the
certificate of the server is made again, and then the client has to pair again. Delete the
server of the client in `client.toml`, or pair again with the same name and it is written
over.

**The document does not come out of the printer of PC1**

- Is the profile of PC1 pointing at the right printer? `rusty-server.exe profile list --data-dir C:\rusty-pc1\data`
- Is the printer of PC1 online? `rusty-cli.exe printers --json` on PC1.
- Is SumatraPDF there? `PC1-SERVER\server.err` says what went wrong.
