# rusty-printer

Let any Windows application print to a printer attached to another PC, with no vendor driver on the client.

- **rusty-server** runs on the PC that owns the real printers. The admin turns installed printers into *profiles*; clients pair with a PIN. The server owns the job queue and prints with normal Windows printing (SumatraPDF).
- **rusty-client** runs on each user PC. It finds a server (LAN scan or IP), pairs, lists profiles, and installs a local Windows printer (e.g. `rusty-printer Kasir`). The user prints from any app; the client forwards the job to the server.

The authoritative technical specification is [`BLUEPRINT.md`](BLUEPRINT.md). Read it first.

## Status

**The server prints, and the client on another machine sends to it over the real network.**
The step roadmap is in `BLUEPRINT.md` §6; progress is tracked in
[`docs/PROGRESS.md`](docs/PROGRESS.md).

- **[`docs/CHECKLIST.md`](docs/CHECKLIST.md) — what has been reached**, what was proven on a
  real Windows machine, and what is still open with the reason for it.
- S00–S06 are done. **S07 (the client service: the spool watcher and the printer install) is
  written and green** — the watcher, the uploader, the printer installer, the Windows service
  and the command line of BLUEPRINT §5.6 are all there, with 8 end-to-end tests against a real
  server. The acceptance on a real Windows is still open.
- The last run over two real Windows machines says `the result is: PASSED`: the pairing, the
  pinning of the certificate, the sending, the print and the state of the job all work.

What works today is the command line:

```bash
rusty-client cli discover --broadcast 192.168.1.255
rusty-client cli pair --server kasir --address 192.168.1.10 --pin 246810
rusty-client cli send --server kasir --profile <id> document.pdf
```

and the document comes out of the printer of the server.

## Layout

```
crates/rusty-proto/   shared types: API DTOs, job states, error codes
crates/rusty-ipp/     minimal IPP (RFC 8010) codec
crates/rusty-server/  server binary: config, SQLite, HTTPS API, queue, print backend, tray, admin UI
crates/rusty-client/  client binaries: service (loopback IPP, uploader, installer) and tray
admin-ui/              vanilla HTML/JS/CSS admin frontend, no build step (planned)
tools/                 spike scripts (PowerShell), sample files (planned)
docs/                  PROGRESS, SPIKE-RESULTS, DECISIONS, guides
handoff/               agent handoff files (read HANDOFF.md first)
```

## Build

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Windows-only code must keep compiling for `x86_64-pc-windows-msvc`:

```bash
cargo check --workspace --target x86_64-pc-windows-msvc
```

## License

Apache-2.0. SumatraPDF (invoked as a separate program, not linked) is GPLv3 — see `docs/DECISIONS.md`.
