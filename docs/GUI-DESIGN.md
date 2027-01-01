# GUI DESIGN — the dashboards of the server and of the client

Status: the design the human agreed to on 2026-12-28. The work is S09 (server) and S10 (client).

This file is the design of the user interfaces. The BLUEPRINT §5.1, §5.3, §5.9 and §S09, §S10
say what the machine does; this file says what the person sees and does.

---

## 1. The decisions the human gave

| # | The decision | Where it comes from |
|---|---|---|
| D1 | A profile that is disabled **cannot be installed** on a client. The client sees it and it says so. A profile that is already installed and then disabled cannot be used to print; it starts working again when the profile is enabled. | human, 2026-12-28 |
| D2 | The PIN is **per profile**, not for the server. The PIN is asked when the profile is installed. There is no PIN of the server. | human, 2026-12-28 |
| D3 | When a name is already taken, the name gets a suffix: `-1`, `-2`, `-3`. | human, 2026-12-28 |
| D4 | Both programs come up in the **tray**. The tray has a menu: close to tray, the checklist of the profiles, the queue of a profile, exit for good, and a way to open the dashboard again. | human, 2026-12-28 |
| D5 | One local admin on the server. No login, no users. | human, 2026-12-28 |
| D6 | The interface is **modern**, and the CSS is good. | human, 2026-12-28 |
| D7 | The data is **kept**. Closing the program does not throw the profiles away; they are still there the next time it starts. | human, 2026-12-28 |
| D8 | Both dashboards have a light/dark switch; its choice is stored in this browser for this dashboard origin. | human, 2027-01-01 |

---

## 2. What comes in the two packages

```
rusty-printer-server.zip
    rusty-server.exe        the server, the tray, the dashboard
    rusty-cli.exe           the command line, for the rare thing the dashboard cannot do
    start-server.cmd        runs it, no installer
    docs/

rusty-printer-client.zip
    rusty-client.exe        the client, the tray, the dashboard
    start-client.cmd        runs it, no installer
    docs/
```

**The installer is optional.** Unzip the file, double-click the `.cmd`, and the tray appears.
An installer (`setup.exe`) may come later for the people who want the program in the menu of
Windows, and it does the same thing and nothing more.

Two packages, not one: the server is installed on the machine with the printers, the client on
the machine that prints. They are never the same machine in the use of this.

---

## 3. The shape of the program

```
┌ PC1 — the server ────────────────────────────────────────────┐
│ rusty-server service (automatic at boot, no user login)     │
│   ├─ the API of the clients      0.0.0.0:47631   (HTTPS)     │
│   ├─ the API of the admin        127.0.0.1:47640 (HTTP)      │
│   └─ queue, workers, print backend                          │
│ rusty-server tray (user session, after login)               │
│   ├─ dashboard                http://127.0.0.1:47640/        │
│   └─ tray icon and menu                                    │
└──────────────────────────────────────────────────────────────┘
                          │ HTTPS
┌ PC2 — the client ────────────────────────────────────────────┐
│ rusty-client.exe                                              │
│   ├─ the service (SYSTEM)        spool watcher, printer      │
│   │                                install and removal       │
│   ├─ the API of the tray         127.0.0.1:47660 (HTTP+SSE) │
│   ├─ the dashboard                http://127.0.0.1:47660/     │
│   └─ the tray                                              │
└──────────────────────────────────────────────────────────────┘
```

**The rule that holds everything together:** the service is the only part that touches the
printers of Windows. The dashboard and the tray only talk to the service. That is already the
rule of BLUEPRINT §5.6 and §5.9, and it is kept.

The dashboard of the client is on `127.0.0.1`, so it is only reachable from the machine
itself. The same for the admin API of the server. One admin on the machine, and no login
(D5), which is the same choice BLUEPRINT §5.1 already made for v1.

### Theme

Each dashboard has a visible, keyboard-accessible button to switch between light and dark
appearance. The choice is applied immediately and stored in `localStorage` on that dashboard's
origin, so the two local dashboards keep independent choices. A missing or unrecognized saved
value uses the current dark appearance. If browser storage is unavailable, the selected theme
still applies for the current page and the dashboard explains that it could not be saved.

---

## 4. The tray

Both programs have a tray icon. The tray is the small menu that comes out of the icon at the
bottom right of the screen.

### The tray of the server

```
┌──────────────────────────────────────────┐
│ 🖨 Rusty Printer Server — RUNNING        │
├──────────────────────────────────────────┤
│ ▣ Kasir          Canon LBP2900    ● ON   │
│ ▣ Gudang         HP DeskJet       ○ OFF  │
├──────────────────────────────────────────┤
│ Dashboard…                              │
│ ▶ Checklist of the profiles              │
├──────────────────────────────────────────┤
│ ✕ Exit for good                         │
└──────────────────────────────────────────┘
```

- The **first line** says the state of the server: `RUNNING`, `STARTING`, `STOPPED`.
- The **list of the profiles** is in the tray itself, with the printer behind it and a dot
  that is green when the profile is enabled and grey when it is not.
- **Clicking a profile** opens the **queue of that profile**: the jobs that came for it, the
  state of each one (`waiting #2`, `printing`, `done`, `failed`), the name of the document
  and the time it came. The queue is handled by the server, so the tray of the server shows
  the real queue of the server, not a copy of it.
- **The checklist of the profiles** is the same list as a small window, with the check of the
  printer (`ready`, `offline`, `no paper`), the number of jobs waiting, and the buttons to
  enable and disable a profile right away.
- **Dashboard…** opens the dashboard in the browser. The tray does not have to be a full
  program.
- **Close** hides the window and leaves the tray alone. The program keeps working.
- **Exit for good** stops the server service and leaves. This is
  the only menu item that stops the program.

### The tray of the client

```
┌──────────────────────────────────────────┐
│ 🖨 Rusty Printer Client — 192.168.1.10   │
├──────────────────────────────────────────┤
│ ▣ 192.168.1.10-Kasir-Rusty      ● READY  │
│ ▣ 192.168.1.20-Gudang-Rusty     ○ ERROR  │
├──────────────────────────────────────────┤
│ Dashboard…                              │
│ ▶ Checklist of the printers             │
├──────────────────────────────────────────┤
│ ✕ Exit for good                         │
└──────────────────────────────────────────┘
```

- Only the profiles that are **installed on this machine** are in the tray. The profiles that
  are on the server but not installed here are not, because they cannot print anything.
- The state next to each one is the state of the **queue on the server side**: `READY`,
  `WAITING #2`, `PRINTING`, `ERROR`. It comes from the server over the API of the client.
- **Clicking a profile** opens Rusty Printer's **print Properties** editor for that installed
  profile. Its saved defaults include copies, pages (all/odd/even), sides, colour, paper and
  orientation, and are sent with every job for the profile.
- The installed-printer card also offers **Windows Properties** as a separate fallback. It
  edits the local Microsoft Print To PDF printer, not the physical printer on the server.
- Print quality is not an app-managed setting while the server uses the SumatraPDF 3.6.1
  command-line backend; the remote printer driver's quality is not controlled by the local
  PDF printer dialog.
- **Exit for good** stops the service too.

### The tray is native, the dashboard is a page

The tray has to be a real icon in the notification area of Windows, so it is native code
(`windows-sys`, `Shell_NotifyIcon`). The dashboard is a page in the browser. The two are not
the same thing and they do not have to be.

---

## 5. The dashboard of the server

```
┌───────────────────────────────────────────────────────────────────────┐
│  🖨 Rusty Printer                                    IP  192.168.1.10 │
│     Server: RUNNING                                  ⧉  192.168.1.10 │
├───────────────────────────────────────────────────────────────────────┤
│                                                                       │
│  PRINTER PROFILES                                  [+ New profile]   │
│                                                                       │
│  ┌─────────────────────────────────────────────────────────────────┐  │
│  │ ● Kasir            Canon LBP2900      ready     ON             │  │
│  │   a note about this profile                                   │  │
│  │   [Disable]  [Change printer]  [Properties]  [PIN]  [Delete]   │  │
│  ├─────────────────────────────────────────────────────────────────┤  │
│  │ ○ Gudang           HP DeskJet         offline   OFF            │  │
│  │   [Enable]   [Change printer]  [Properties]  [PIN]  [Delete]   │  │
│  └─────────────────────────────────────────────────────────────────┘  │
│                                                                       │
│  PAIRED CLIENTS                          RECENT JOBS                  │
│  PC2-Kasir      seen 2 minutes ago        #41  Kasir   done    14:02 │
│  [Revoke]                                #42  Kasir   printing 14:03 │
├───────────────────────────────────────────────────────────────────────┤
│  ▪ The queue of every profile is in the tray, and in the window that  │
│    comes out of it.                                                   │
└───────────────────────────────────────────────────────────────────────┘
```

### Making a profile

The button **+ New profile** opens a window in the middle of the page:

| Field | What it does |
|---|---|
| **Name** | the name the clients see. It has to be there. It cannot be the name of another profile. The names are compared without the case, so `Kasir` and `kasir` are the same name. |
| **Printer** | the list of the printers of the machine. The printer of a profile cannot be the printer of another profile, and this is checked when the profile is made **and** when the printer is changed. |
| **PIN** | optional. When it is there, the client has to give it when the profile is installed. It is never written down in plain text, only its hash. |
| **Defaults** | copies, both sides, paper, colour, orientation. These are the settings a job gets when the client asks for nothing in particular. |

When the name or the printer is already taken, the window says so in plain words and does not
close:

```
The name 'Kasir' is already used by another profile. Pick another name.
The printer 'Canon LBP2900' is already used by the profile 'Gudang'.
A profile cannot share a printer with another profile.
```

### The rules of a profile

1. **The name is unique.** The comparison is without the case. The database has a unique
   index on it, so two people who press the button at the same time cannot make the same
   name twice.
2. **The printer is unique.** One printer is for one profile. Two profiles on one printer
   would fight over the same paper.
3. **The PIN is per profile** (D2). There is no PIN of the server any more. The old PIN of the
   server stays in the database as it is, so an old client keeps working, and it is not
   asked for any more.
4. **Disabling** (D1):
   - the profile is still in the list, and it is still found by a client that asks for it,
   - a client that wants to install it is told: *"this profile is disabled on the server"*,
     and it cannot be installed,
   - a profile that is already installed on a client keeps its printer, but a job for it is
     refused, and the client is told why,
   - when the profile is enabled again, the printer that is already installed works at once.
     Nothing has to be done again.
5. **Changing the printer** does the same checks as making a profile. The old printer of the
   profile is left alone — it belongs to the person.
6. **Deleting** asks first: *"Three clients have this profile installed. Their printers are
   taken away when it is deleted. Go on?"* The clients are told, so they take the printer
   away on their side too.

### The IP of the machine

The IP of the machine is in the header, and clicking it puts it in the clipboard. There is
one IP, the one that is used for the network of the machine. The list of all the addresses of
the machine is in the window of the system, in case there is more than one.

---

## 6. The dashboard of the client

```
┌───────────────────────────────────────────────────────────────────────┐
│  🖨 Rusty Printer Client                                        PC2-Kasir│
│                                                                       │
│  SERVER                                                               │
│  ┌─────────────────────────────────────────────────────────────────┐  │
│  │ Address            [ 192.168.1.10:47631 ]  [Scan]  [Forget]     │  │
│  └─────────────────────────────────────────────────────────────────┘  │
│                                                                       │
│  The result of the scan:                                              │
│  ● Server is running. 2 profiles are there.                           │
│  ○ The server is not answering. Check: is rusty-server.exe running?  │
│    Is the address right? Is the port 47631 open in the firewall?      │
│  ● The server is running, but there is no profile yet. Ask the admin  │
│    of the server to make one.                                         │
│                                                                       │
│  PROFILES OF THE SERVER                                               │
│  ┌─────────────────────────────────────────────────────────────────┐  │
│  │ Kasir    Canon LBP2900    PIN: yes     [Install]                │  │
│  │ Gudang   HP DeskJet       PIN: no      [Install]                │  │
│  │ Ware     Epson L3150      disabled  — cannot be installed       │  │
│  └─────────────────────────────────────────────────────────────────┘  │
│                                                                       │
│  PRINTERS INSTALLED ON THIS MACHINE                                  │
│  ┌─────────────────────────────────────────────────────────────────┐  │
│  │ 192.168.1.10-Kasir-Rusty     [Properties]  [Remove]              │  │
│  └─────────────────────────────────────────────────────────────────┘  │
└───────────────────────────────────────────────────────────────────────┘
```

### The scan

The person types the address of the server and presses **Scan**. There are three answers,
and each one says what to do:

| The situation | What is said |
|---|---|
| The server is not there | *"The server is not answering. Check: (1) is `rusty-server.exe` running on that machine? (2) is the address right? (3) is the port 47631 open in the firewall?"* |
| The server is there, but there is no profile | *"The server is running, but there is no profile yet. Ask the admin of the server to make one."* |
| The server is there and there are profiles | the list of the profiles appears |

The scan never hangs. A server that is not there gives up after a short time and says so.

### The install

The person presses **Install** on a profile.

1. If the profile has a PIN (D2), it is asked for. It is not shown while it is typed. A
   wrong PIN says *"wrong PIN"* and asks again, five times, and then it stops.
2. The PIN is kept as a **hash**, never as the PIN itself. The server checks it every time a
   job comes for that profile.
3. The printer is made on this machine, with the name **`[IP]-[ProfileName]-Rusty`**, for
   example `192.168.1.10-Kasir-Rusty` (D3: when the name is taken, it gets `-1`, `-2`).
4. The port of the printer is a file that belongs to that profile alone, so two profiles never
   fight over one file.
5. The settings of the printer are locked to what the profile can really do: the paper, the
   orientation, the colour, the both sides, and one copy.
6. The printer appears in the grid of the installed printers, and in the tray.

### The remove

The button **Remove** takes the printer and its port away, by the exact name and the exact
port that were used when it was made. The printers of the person are not touched, and the
check of that is a test of its own.

### The properties

The installed-printer card has **Print Properties** for Rusty Printer-managed per-profile
defaults: copies, page selection (all/odd/even), orientation, colour, sides and paper. These
settings are sent with each document and applied by the server. **Windows Properties** remains
available separately for the local Microsoft Print To PDF printer; it does not set the
physical printer's quality on the server. Quality is not currently exposed by the server's
SumatraPDF command-line backend.

---

## 7. The API that the dashboards use

### The server — `/admin/api/`, only from 127.0.0.1

| Method | Path | What it does |
|---|---|---|
| GET | `/admin/api/system` | the IP of the machine, the version, the state, the addresses |
| GET | `/admin/api/printers` | the printers of the machine, with their state |
| GET | `/admin/api/profiles` | all the profiles, the disabled ones too |
| POST | `/admin/api/profiles` | make a profile; the name and the printer are checked |
| PATCH | `/admin/api/profiles/{id}` | rename, change the printer, enable or disable, the defaults |
| DELETE | `/admin/api/profiles/{id}` | delete the profile |
| PUT | `/admin/api/profiles/{id}/pin` | set the PIN of the profile, or take it away |
| GET | `/admin/api/clients` | the paired clients and the time of the last sight |
| DELETE | `/admin/api/clients/{id}` | revoke a client |
| GET | `/admin/api/queue` | the queue of every profile |
| GET | `/admin/api/queue/{profile_id}` | the queue of one profile |
| POST | `/admin/api/jobs/{id}/cancel` | cancel a job |
| GET | `/admin/api/history` | the jobs of the last days |

### The server — the change to `/api/v1/profiles`

The list the clients get grows three fields: `enabled`, `has_pin` and `printer_name`. The
PIN itself never comes back to a client. The profile that is disabled is **still in the
list** (D1 says the client sees it and it says so), and it is the client that refuses to
install it.

The job of a profile that has a PIN carries the PIN in the header `X-Profile-Pin`. A job
without it, or with a wrong one, is refused with `401` and the reason in plain words.

### The client — the control API on 127.0.0.1

| Method | Path | What it does |
|---|---|---|
| GET | `/control/api/system` | the name of the machine, the state of the service |
| GET | `/control/api/servers` | the servers that are known, and whether they answer |
| POST | `/control/api/servers/scan` | scan an address: the state and the profiles |
| POST | `/control/api/servers` | keep a server and its token |
| DELETE | `/control/api/servers/{id}` | forget a server |
| GET | `/control/api/installed` | the printers that are installed here |
| POST | `/control/api/installed` | install the printer of a profile |
| DELETE | `/control/api/installed/{id}` | remove the printer and its port |
| PATCH | `/control/api/installed/{id}` | the properties of the printer |
| GET | `/control/api/events` | the stream of events, for the toasts and the state |

---

## 8. The data that is kept (D7)

Closing the program does not throw anything away.

| Where | What is kept | How |
|---|---|---|
| The server | the profiles, the PINs of the profiles, the clients, the jobs, the history | the SQLite file of the server, in its own folder |
| The client | the servers that are known, the tokens, the PINs of the profiles (as hashes), the printers that are installed | `client.json` and `installed.json`, in `%ProgramData%\RustyPrinter\client\` |

So the second time the server is started, the profiles are there, and the client does not
have to be set up again. The only thing that is asked again is the PIN of a profile, when
the profile is installed for the first time on a machine.

---

## 9. The look of it (D6)

The style is the same on both dashboards, and it is the same style that this project uses
elsewhere: dark, glass, soft edges, one colour for the good and one for the bad.

- The colours: the background is a very dark blue-black, the panels are glass on it with a
  soft edge of light, the text is near-white, and the good is a green and the bad is a red.
- The panels have a soft shadow and a round corner of 14 pixels, and the edges of the glass
  catch the light.
- The type is the one of the system, and the sizes go by steps: 12, 13, 15, 18, 24, 32.
- The buttons come in three kinds: the main one that is filled with the colour of the
  accent, the quiet one that is only an edge, and the dangerous one that is red.
- Every list row has a light border that turns to the colour of the accent when the mouse
  is on it.
- The state of a thing is never only a colour: there is a dot **and** a word.
- The page works on a phone as well, because the dashboard of the client is looked at from
  the phone of the person sometimes. The tables turn into cards under 900 pixels.
- The page can be put on the home screen of a phone as an app (a web manifest and a service
  worker), so it opens without the frame of the browser.

The CSS is written by hand, plain CSS, no build step and no framework. The page is in the
binary, so there is nothing to install to see it.

---

## 10. The steps of the work

| Step | What is built |
|---|---|
| **S09** | the admin API of the server, the dashboard of the server, the tray of the server, the column of the PIN per profile in the database, the unique name and the unique printer |
| **S10** | the control API of the client, the dashboard of the client, the tray of the client, the scan with its three answers, the install with the PIN of the profile, the properties |
| **S11** | the installers, which are optional |
| **S12** | the test matrix and the guides |

S09 comes first, because it is the one that can be done and seen on its own. S10 needs the
events of S08 for the state of the queue in the tray, but it can start without them.

### The parts that change in the machine

| Part | Now | After |
|---|---|---|
| `profiles` table | `id, name, windows_printer, enabled, defaults_json, created_at` | `+ pin_hash`, and a unique index on `name` |
| `profiles` the printer | nothing | a unique index on `windows_printer` |
| the PIN of the server | `settings.pin_hash` | it stays, but nothing asks for it any more |
| the profile that the client gets | `id, name, printer_status, defaults` | `+ enabled, has_pin, printer_name` |
| the job | the token of the client | `+ X-Profile-Pin` when the profile has a PIN |
