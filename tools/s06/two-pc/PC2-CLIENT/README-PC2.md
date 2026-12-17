# PC2 — the client

This folder is for the **second PC**: the one with the **user** on it. It runs the client of
rusty-printer, it finds the server of PC1 on the network, it pairs with it, and it sends
documents that are printed on PC1.

This machine needs **no printer** and **no SumatraPDF**.

## What is in this folder

| file | what it is |
|---|---|
| `rusty-client.exe` | the client |
| `pc2.cmd` | the run of this PC, all in one |
| `pc2.ps1` | what `pc2.cmd` calls |
| `README-PC2.md` | this page |

The result of the run goes to `PC2-CLIENT\result\`.

## What you need from PC1

**Only the PIN.** The same one as on PC1.

The rest is found by the run itself:

- **the address** of PC1 comes from the answer of the discovery. It is not `127.0.0.1` — that
  is this machine itself — and the discovery knows the address of the machine that answered.
- **the id of the profile** comes from the server, after the pairing. It does not have to be
  copied over.

When the discovery cannot work — a router that isolates the two machines from each other —
the address of PC1 has to be given by hand, and the run asks for it.

## The run

**The server of PC1 has to be running already.** The pairing and the sending happen over the
network, so the server has to be there.

In this folder:

```text
pc2.cmd
```

It asks for the PIN, and nothing else when the discovery works.

Or give everything as options, so there is nothing to type:

```text
pc2.cmd -Address 192.168.1.10 -Pin 246810 -Profile 6f9630adf841ba96006413518872ff45
```

Then it:

1. **looks for the servers on the network** with the datagram of UDP on the port 47632,
2. **pairs** with the server of PC1 with the PIN, and writes down the fingerprint of the
   certificate of PC1 and the token of the client,
3. **reads the profiles** of the server,
4. gives the client a document that is **not a PDF**, and it has to be refused before it goes
   out to the network,
5. pairs with a **wrong PIN**, and it has to be refused,
6. **sends the document** with two copies, and waits for the job to be done,
7. changes the **fingerprint** in the file of the configuration, and the client has to refuse
   the server whose certificate is not the one that is pinned.

The last line of `report.txt` is `the result is: PASSED` or `the result is: FAILED`.

## The result

| file | what it is |
|---|---|
| `report.txt` | the whole run, written as it goes |
| `client-*.out`, `client-*.err` | what the client said, for each call |
| `client.toml` | the configuration of the client, with the fingerprint and the token |

**The token is in there.** The file of the configuration is
`%ProgramData%\rusty-printer\client.toml`, and it is for the service account only. When the
run is over, zip `PC2-CLIENT\result` and send it back — but look at it before you do, and
take the token out of it if you do not want it in the mail.

## When it does not work

**"no server was found on the network"**

- Is the server of PC1 running? The window of PC1 has to be open.
- The firewall of PC1? The two rules are in `README-PC1.md`.
- The router isolates the two machines from each other? That is the thing that stops a
  datagram of UDP between two wireless machines. **The pairing by hand still works**, so the
  run can go on:

  ```text
  rusty-client.exe pair --server kasir --address 192.168.1.10 --pin 246810
  ```

**"the pairing fails"**

- The PIN is not the same as on PC1?
- The address is `127.0.0.1`? That is this machine itself. The address of PC1 has to be the
  one of `ipconfig` on PC1.
- The server of PC1 has no PIN? On PC1: `rusty-server.exe info --data-dir C:\rusty-pc1\data`

**"the certificate of the server has the fingerprint … and the one that is pinned is …"**

The certificate of the server is not the one that was pinned. That happens when the
certificate of PC1 is made again, and then the client has to pair again. Pairing again with
the same name writes over the old one.

**The job does not become `done`** — the print on PC1 did not work. `C:\rusty-pc1\result\server.err`
on PC1 says what went wrong.
