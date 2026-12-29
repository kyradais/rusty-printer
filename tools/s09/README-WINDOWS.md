# Rusty Printer

The program that prints from one machine on a printer of another machine.

There are two programs in two zips. There is no installer, and nothing has to be installed:
take the zip out, take it apart in any folder, and run the exe.

## The server

`rusty-printer-server.zip` holds:

- `rusty-server-gui.exe` — starts the server, dashboard and tray without a CMD window,
- `rusty-server.exe` — the server process and its console commands, started by the GUI launcher,
- `SumatraPDF.exe` — the program that does the printing (GPLv3, of Krzysztof Kowalczyk),
- `SumatraPDF-LICENSE.txt` — the license of that program,
- `README-WINDOWS.md` — this file.

Run `rusty-server-gui.exe` on the machine that has the printer. It opens its dashboard in
the browser, and it puts an icon in the corner of the screen. The console binary remains
available for commands such as `rusty-server.exe profile list`.

**Keep `SumatraPDF.exe` next to `rusty-server.exe`.** The server calls it as a child
process to do the printing, and it looks for it in the folder of itself. Without it, the
server starts and the dashboard works, but every print says that the program is not there.

The dashboard is on `http://127.0.0.1:47640/`. The dashboard of the server:

- makes a profile: a name of its own, the printer of the machine that does the printing,
  and a PIN that is not needed,
- turns a profile off and on, changes the printer of a profile, and takes a profile away,
- shows the address of the machine of the server, which is the address the clients need,
- shows the list of the printers of the machine.

A printer cannot be the printer of two profiles, and two profiles cannot have the same name.
The server says so when it is asked for something that cannot be.

The icon in the corner of the screen has the list of the profiles, the number of the
documents that wait for each of them, a click that turns a profile off or on at once, a
button for the dashboard and a button to go out of the server for good.

## The client

`rusty-printer-client.zip` holds:

- `rusty-client-gui.exe` — starts the client dashboard and tray without a CMD window,
- `rusty-client.exe` — the client process and its console commands, started by the GUI launcher.

Run `rusty-client-gui.exe` on the machine that prints. It opens its dashboard in the browser,
and it puts an icon in the corner of the screen.

The dashboard is on `http://127.0.0.1:47641/`. The dashboard of the client:

- takes the address of a server and scans it,
- says so when the server is not there, and says how to check it,
- says so when the server is there but has no profile yet,
- shows the profiles of the server, and asks for the PIN of a profile when it has one,
- installs a profile as a printer of Windows, named `[IP]-[ProfileName]-Rusty`,
- takes a profile away, and the printer of it goes away with it,
- opens the settings of the printer of a profile: the quality, the gray, the two sides and
  the rest of what Windows has,
- says how many documents are waiting to be sent to the server, so a print that did not
  arrive can be seen.

**The program watches the printers while the dashboard is open.** The document that is
printed goes to the port of the printer, and the program takes it from there and sends it
to the server. So the program has to be running. It is enough to leave the dashboard open,
or to put the icon of the corner of the screen in the folder of the programs that start
with Windows.

**Taking a printer away asks first.** The program asks "Is that what you want?" before it
takes a printer or a server away, and the answer is *Take away* or *Keep it*. Nothing is
taken away without that answer.

A profile that is turned off on the server is still found and still shown, and it cannot be
installed. When the admin of the server turns it on, it can be installed, and it can be
used to print.

The icon in the corner of the screen has the profiles that are installed on this machine,
the number of the documents that wait for each of them on the server, a click that opens
the settings of the printer of it, a button for the dashboard and a button to go out of the
client for good.

## What is written down, and where

The program does not keep anything in its memory only. Everything is written down, and it
is read back the next time, so the dashboard can be closed and opened again as often as
the person wants, and the printers keep working.

The server writes its profiles in the folder of the user:

- `%LOCALAPPDATA%\rusty-printer\server\`

The client writes its servers, its PINs and its printers in the folder of the user:

- `%LOCALAPPDATA%\rusty-printer\client\`

## The printer on the client

The printer of a profile is made on the client, and it is not a printer of the server: it
is a printer of the client that sends the document to the server.

The name of it is `[IP]-[ProfileName]-Rusty`. When that name is taken already, it gets a
number on the end: `-1`, `-2`, and so on.

The port of the printer is made by the program too, and it goes away with the printer.

## The firewall

The server listens on the port 47631. When the program asks the Windows for the firewall,
let it in. Without that, the client cannot reach the server.

## How the client finds the server

The dashboard of the client has a field where the address of the server is written by hand:

```
192.168.1.10:47631
```

The port is 47631 when it is left out. The name is optional, and without it the name of the
server is made of the address.

When the address is given and Scan is pressed, the client asks the server, pairs with it and
writes it down. The server is in the list from then on, also after the page is refreshed.

The port 47631 of the server has to be open in the firewall of the machine of the server. In
PowerShell of that machine, as an administrator:

```powershell
New-NetFirewallRule -DisplayName "rusty-printer" -Direction Inbound -LocalPort 47631 -Protocol TCP -Action Allow
```

## The log

When the program does not do what it should, the reason is in a text file:

- the server: `%ProgramData%\rusty-printer\rusty-printer.log`
- the client: `%ProgramData%\rusty-printer\client\rusty-printer.log`

When the folder of the program data cannot be written in, which is the case for a person who
is not an administrator, the folder of the user is used instead
(`%LOCALAPPDATA%\rusty-printer\`). The server says on the screen where it keeps its data
when it starts, and that line is the first line of the log.

## The word of the end

The icon of the corner of the screen and the two dashboards are only made on Windows.
