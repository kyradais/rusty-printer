# CHANGELOG

Newest first. One entry per meaningful change.

### v0.4.0 dirilis

Versi workspace disiapkan sebagai `0.4.0` untuk rilis fitur setelah `v0.3.0`. Panduan paket
Windows diperbarui agar menjelaskan pemisahan Server Service/tray, instalasi Client Service,
Properties cetak yang dikelola aplikasi, dan penyimpanan tema dashboard.

`cargo build --workspace`, `cargo test --workspace`, dan `cargo fmt --all -- --check` lulus.
Build release Windows GNU berhasil dengan Rust stable 1.101.0; kedua ZIP lulus pemeriksaan
CRC, isi, README, dan kecocokan hash executable terhadap binary hasil build. Release dipublikasikan
sebagai [`v0.4.0`](https://github.com/kyradais/rusty-printer/releases/tag/v0.4.0); kedua aset
diunduh ulang dan hash-nya cocok. Uji runtime Windows dan browser masih tertunda.

- `rusty-printer-server.zip`: 14.030.657 byte, SHA-256
  `be1f0d53ff44a1e81cc8a14faf3cab0dfee48db3b961668c939b735da323993c`
- `rusty-printer-client.zip`: 2.295.218 byte, SHA-256
  `cf880cbf2f80039242f9a4130ded6867473c799e5c7b8c709981d7999d8ce884`

### BL-019: tema light/dark pada kedua dashboard

Atas persetujuan human, Server dan Client dashboard kini memiliki tombol tema yang bisa
digunakan dengan keyboard dan screen reader. Tema diterapkan sebelum CSS ditampilkan, disimpan
per origin browser di `localStorage`, dan dipulihkan saat reload; nilai storage yang tidak
dikenal kembali ke tema gelap. Jika storage ditolak browser, tema tetap berubah untuk halaman
aktif dan dashboard memberi tahu bahwa pilihan tidak dapat disimpan.

`node --check` pada kedua script dan harness perilaku Node (toggle, persist/reload, fallback
nilai invalid, status aksesibilitas, bootstrap sebelum stylesheet, serta error storage) lulus.
`cargo test --workspace` dan `cargo fmt --all -- --check` juga lulus. Uji visual dan reload di
browser nyata masih menunggu.

### BL-017/S11b: implementasi awal service Server dan tray interaktif

Human menyetujui implementasi dua tahap. S11b menambahkan perintah Windows Service Server
(auto-start saat boot), memisahkan tray/dashboard ke proses sesi pengguna, menyediakan aksi
Exit untuk menghentikan service, dan membawa direktori database yang ada ke command line
service. `service install --data-dir <folder>` dapat memilih direktori secara eksplisit.
S11c (pengaturan autostart dari menu tray) belum dimulai; tema light/dark tetap di BL-019.

`cargo test --workspace` dan `cargo fmt -p rusty-server -- --check` lulus. Clippy crate masih
terhalang lint yang sudah ada pada `admin_api.rs` dan `api.rs`. Cross-check Windows GNU dan MSVC
tidak dapat dijalankan karena target-target tersebut belum terpasang. Boot-before-login, akses
service ke data/printer, dan tray setelah login masih menunggu uji nyata Windows 10/11; S11b
belum selesai.

Pemeriksaan lanjutan memperbaiki pelaporan Service Control Manager: service sekarang tetap
`START_PENDING` (dengan checkpoint berkala) saat server memulai, melaporkan `RUNNING` setelah
listener API berhasil dibuka, dan hanya melaporkan `STOPPED` setelah proses server selesai
berhenti. Kegagalan pemanggilan status kini dilaporkan, bukan diabaikan. Saat uji Windows,
pastikan akun LocalSystem dapat membaca/menulis direktori data lama dan mengakses printer.

### v0.3.0 dirilis: Properties client dan menu tray Windows

Versi workspace dinaikkan menjadi `0.3.0`. Rilis ini memuat Properties cetak per profil Client
beserta kompatibilitas opsi lama, dan perbaikan message pump untuk context menu tray Windows
Client maupun Server. Binary Windows GNU release dibangun; ZIP Server dan Client diverifikasi
isi, CRC, dan kecocokan binary-nya, lalu diunggah sebagai aset GitHub Release
[`v0.3.0`](https://github.com/kyradais/rusty-printer/releases/tag/v0.3.0). Unduhan ulang aset
rilis cocok dengan hash lokal. Uji tray manual di Windows 10/11 masih belum dilakukan.

- `rusty-printer-server.zip`: 14.021.494 byte, SHA-256
  `e56250427473f4cca8123d285108f7ea169afef5922c25770f1eac38335b04ea`
- `rusty-printer-client.zip`: 2.315.125 byte, SHA-256
  `7d0da883c18686ee7c36f6ed3fd1bee52f5e16bcd0ac2621e36609f07dfd1909`

### BL-018/S10c: message pump native tray ditambahkan

Human melaporkan icon tray tampil tetapi klik kanan tidak membuka menu. Pemeriksaan source
menemukan thread tray membuat hidden window Windows namun hanya menunggu channel Rust; message
loop Win32 tidak pernah dijalankan. Karena itu Windows tidak memproses klik yang memunculkan
context menu. Shared `rusty-tray` kini memompa message queue native pada thread yang membuat
icon, dan memasang menu awal langsung saat icon dibuat. Dengan begitu menu Dashboard, profil,
dan Exit dapat menerima event untuk Client maupun Server.

`cargo test --workspace`, `cargo fmt -p rusty-tray -- --check`, Clippy `rusty-tray` untuk
Windows GNU, dan Windows GNU release build lulus. ZIP Server dan Client dibuat ulang, isi,
CRC, dan binary terbaru diverifikasi. Workspace-wide fmt/Clippy masih menunjukkan masalah
yang sudah ada di luar tray crate. Uji klik kanan dan aksi menu secara langsung pada Windows
10/11 masih diperlukan.

### BL-016/S10b diimplementasikan; menunggu uji Windows

Properties cetak sekarang dapat dibaca dan disimpan sebagai default per profil terpasang di
Client. Kartu printer dashboard dan menu profil tray membuka editor Rusty Printer; dialog
Properties Windows tetap tersedia sebagai fallback terpisah. Kedua jalur watcher menggunakan
opsi tersimpan saat mengirim job. Opsi all/odd/even melintasi API dan diterjemahkan ke token
SumatraPDF. Parser server tetap ketat pada field tak dikenal, tetapi menerima field `pages`
yang baru; opsi dari request lama tetap berarti semua halaman.

`cargo test -p rusty-proto -p rusty-client -p rusty-server`, `cargo test --workspace`,
`cargo check --workspace --target x86_64-pc-windows-gnu`, dan `node --check` untuk dashboard
lulus. `cargo fmt --all -- --check` dan Clippy workspace masih gagal pada masalah formatting
dan lint yang sudah ada di workspace; tidak ada perubahan massal yang dibuat untuk menutup
masalah di luar langkah ini. Write list S10b di BLUEPRINT diperbarui untuk mencakup parser
options server yang diperlukan. Uji Properties dan cetak manual pada Windows 10/11 masih
diperlukan.

### BL-017 diusulkan: settings kedua aplikasi dan tema dashboard

BACKLOG mencatat permintaan human untuk area Settings di Server dan Client: toggle Windows
autostart, tema light/dark yang disimpan di browser `localStorage`, serta ruang untuk setting
tambahan yang perlu disepakati. Hubungannya dengan BL-012 dan startup Windows Service client
dicatat sebagai keputusan terbuka; belum ada perubahan kode atau desain yang dipromosikan.

### BL-016/S10b dimulai: properties cetak dikelola Client

Human menyetujui default cetak tersimpan per profil, editor Rusty Printer di tray/dashboard,
dan dialog Properties Windows sebagai fallback terpisah. Opsi dasar serta pemilihan halaman
all/odd/even masuk cakupan; quality tidak ditampilkan karena backend SumatraPDF CLI yang
dipakai tidak menyediakan kontrol itu. Kode belum diubah pada saat pencatatan keputusan ini.

### Exit tray server/client ditegaskan dalam scope dan daftar

Scope dan judul backlog BL-010/BL-011 kini menegaskan aksi Exit pada kedua tray: Exit server
menghentikan proses server yang berjalan, dan Exit client menghentikan aplikasi client. Ini
berbeda dari menutup dashboard; rancangan aksi Exit sudah ada di S09/S10 dan implementasi tray.

### BL-015: launcher GUI Windows, ZIP portable, dan rilis v0.2.0

Atas persetujuan human, langkah S11a menambahkan launcher GUI khusus untuk server dan client
agar pengalaman desktop tidak terikat pada jendela CMD. Binary CLI tetap console, service client
tetap terpisah, dan installer/autostart tetap di S11.

Kedua launcher sekarang meluncurkan binary desktop yang sudah ada dengan `CREATE_NO_WINDOW`,
mengarahkan stdout/stderr ke log aplikasi, dan menampilkan dialog Windows jika peluncuran gagal.
`cargo build --workspace`, `cargo test --workspace`, dan cross-check Windows GNU lulus. Uji
perilaku di Windows 10/11 masih menunggu; format/Clippy workspace memiliki kegagalan lama di
file di luar langkah ini, dan check MSVC terhalang karena `lib.exe` tidak tersedia.
Atas permintaan human, pembuat ZIP portable juga diperbarui agar ZIP server/client membawa
launcher GUI dan binary pendampingnya. Release Windows GNU berhasil dibangun dan kedua ZIP lolos
validasi isi serta CRC. Workspace dinaikkan ke versi `0.2.0` untuk rilis fitur launcher. Paket
final `rusty-printer-server.zip` berukuran 14.024.091 byte, SHA-256
`5a19c3b8de8c28b4745dc22d12632c23fbba05843199cc5af75b411d68b8fd9b`; `rusty-printer-client.zip`
berukuran 2.295.931 byte, SHA-256
`0f61b70229524da58fe10731d5c1316606830d33e83e75ba8a45eadcc87ccffd`. Uji launch nyata di
Windows 10/11 masih belum dilakukan. Commit `445493e` sudah dipush ke `main`; GitHub Release
`v0.2.0` sudah diterbitkan dengan kedua ZIP sebagai aset.

### Sisa artefak uji `a.*`, `b.*`, dan `c.*` dibersihkan

Delapan file root dari percobaan capture exit code dan output—`a.code`, `a.err`, `a.out`,
`b.code`, `b.err`, `b.out`, `c.err`, dan `c.out`—dihapus. File-file ini tidak dirujuk oleh
source, script, atau konfigurasi, dan bukan hasil yang diperlukan proyek.

### The client did not print, the properties said "The Argument are Invalid", and nothing asked before it took a printer away

Three things were wrong in the client, and all three are fixed and tested.

**The print never left the client.** The watcher of the ports only ran as a Windows
service. The dashboard that a person opens by hand showed the printers and the lines, and
nothing watched the ports. So the document that was printed went into the port of the
printer and stayed there: it never reached the server, and it never got a place in the
line. The watcher runs next to the dashboard now, and it takes its profiles from the list
of the printers that are installed, and it takes them again from time to time, because a
printer can be installed while the dashboard is open.

The dashboard and the service can both be running on the same machine, and both of them
watch the ports. So a document is claimed before it is sent, with a file of its own that
only one worker can make. The one that gets it sends it, and the other one goes on with
the next document. A worker that died does not hold a document for ever.

The dashboard says how many documents are waiting to be sent, so a print that did not
arrive can be seen.

**The properties said "The Argument are Invalid".** The program asked Windows for the
properties of the printer with `printui.dll,PrintUIEntry /S -n <name>`. The `/S` is the
flag of the *server*, so Windows was asked for the properties of a server that is not
there, and `-n` is not a flag of the program at all. So Windows said the argument is
invalid, and no window came up.

The window of the properties is opened now by the method of the printer itself,
`Win32_Printer.OpenProperties`, which is the way Microsoft says the window of the
properties of a printer is opened. The tool of the print system is the way out, and it is
used when the first one does not work: the flag of the properties of a printer is `/p`, and
the name of the printer goes right behind the `/n`.

**Nothing asked before it took a printer away.** The program took a printer away and took
a server away as soon as the button was pressed. Now it asks first: the question is
"Is that what you want?", and the answer is *Take away* or *Keep it*. Nothing is taken away
without that answer.

There was one more thing in the way of taking a printer away: the dashboard asked for the
name of the server, and the printer of a profile is on one server only. So the name was
empty, and the printer was not taken away. The route that takes a printer away does not
ask for the name of the server any more.

### The dashboard of the client was empty, and the address of the server could not be given

The dashboard of the client showed nothing when it was refreshed, and there was no way to
give the address of the server by hand. Three things were wrong.

**The panel of the scan was hidden and nothing ever opened it.** The page had the panel with
the field for the address, but the panel carried the `hidden` attribute, and there was no
line of code anywhere that took it away. So the field was there and could not be seen. The
panel is visible now.

**The scan never wrote the server down.** The scan asked the server, paired with it and
showed the profiles, and then it threw the pairing away. The server was nowhere in the list
of the client, so the list was empty after a refresh, and the printer of a profile could not
be installed either, because the server of it was not there. The scan writes the server down
now, and the list of the client is not empty after a refresh.

**One failure emptied the whole page.** The refresh called the three parts of the page one
after the other, and one that failed stopped the ones after it. So the page could be empty
because the list of the printers could not be read. Every part is called on its own now, and
the part that failed says what is wrong.

There is one more thing, and it is not in the program but in the browser of the person. The
service worker gave the old page first and put the new one in the cache for later. So a
person who refreshed the page kept looking at the old page, and the program did not do
anything in their eyes. The page comes from the network first now, and the cache of the
shell is thrown away and made anew when the shell changes.

There is a new test file, `crates/rusty-client/tests/control_api.rs`, with four tests. It
holds a real server of the product and calls the control API of the client, and it proves
that a server that is scanned is written down, that it is not written down twice, and that a
server that is not there is not written down at all.

### The 422 of the dashboard of the server

Making a profile in the dashboard of the server gave 422 Unprocessable Entity, and the
profile was not made.

The reason was the name of the paper. The page sent `"media": "A4"`, and the API wants the
name of the paper in small letters, because that is the shape of the enum of the paper on
the wire: `"a4"`. The body could not be read, so the answer was 422. The sides of the paper
had the same fault: the page sent `"duplex"`, and the API wants `"duplexlong"`.

Two things are fixed. The page sends the names the API wants, and the paper of the page has
every paper the API knows, and not only three. The API takes the old names as well, so a
dashboard that is a little older still works.

The answer of the server was not useful either: it said 422 and nothing else, because the
body of the framework is not JSON and the page could not read it. The server says now which
field is wrong: "the field 'defaults.media' cannot be read: ...". So the next time it
happens, the person knows what to change.

There is a new test file, `crates/rusty-server/tests/api_admin.rs`, with nine tests. It
holds the body that the dashboard sends, copied out of the page, so the two cannot drift
apart again without a test going red.

### When the exe is opened with the mouse

A person who takes the zip, takes it apart and opens the exe with the mouse wants the
program to run. Four things stopped that, and all four are fixed.

**The exe closed right away.** Without a word on the command line, both programs printed
the text of their help and went out. The window of the console was there for a moment and
then it was gone, and the person was left with nothing. Now the server starts when the exe
is opened, and the client opens its dashboard.

**The dashboard did not open when the icon of the tray could not be made.** The browser was
opened only when the tray came up, and the tray can fail. Now the browser is opened in any
case, and the tray is the small extra.

**The folder of the program data could not be made.** `%ProgramData%` belongs to the
administrator, and a person who opens an exe is not an administrator most of the time. The
folder of the user is used then, and the server says where it keeps its data.

**There was nowhere to read the reason.** Now there is a log file: `rusty-printer.log` in
the folder of the data. Every fault is written in it.

The four were found because the exes were run under Wine, and the way they behave with the
mouse was looked at.

### The two portable packages, and what was proved

The two zips are built by `tools/s09/make-package.sh`. There is no installer in them: the
person takes the zip out, takes it apart in any folder and runs the exe.

- `rusty-printer-server.zip` — 13741760 bytes —
  sha256 `ee050f37af6351628f7b5c7bad7220b71998b5611f550e60c6760c8bad95a087`
  (`rusty-server.exe`, `SumatraPDF.exe`, `SumatraPDF-LICENSE.txt`, `README-WINDOWS.md`)
- `rusty-printer-client.zip` — 2087259 bytes —
  sha256 `70389f05a8d6b4e0d5e653dbacd849866c578344852398b6a98b50635dad4c05`
  (`rusty-client.exe`, `README-WINDOWS.md`)

The exe needs nothing of the outside: the only libraries it wants are the ones of Windows
itself.

**The program that prints is in the package of the server.** The server calls SumatraPDF as
a child process, so it cannot print without it. SumatraPDF is a program of another author
(GPLv3), so it is not in the repository, but it is in the package, so a person who takes
the zip can print right away. `tools/s09/get-sumatra.sh` fetches it and checks its hash,
and `tools/s09/make-package.sh` puts it in the package.

The server says where that program is when it starts, and the dashboard says it when it is
not there.

**What was proved on a real run of the program:**

- the server starts, and the dashboard is on `http://127.0.0.1:47640/`,
- the dashboard shows the address of the machine (`10.0.0.95`),
- a profile is made with a name, a printer and a PIN, and the PIN is never given back,
- a name that is taken gets the number on the end (`Kasir` and `Kasir-1`),
- a printer that is used by a profile is refused for another profile,
- a profile is turned off and on again, and the line of it is seen,
- the client pairs with the server, and the profiles of the server are seen,
- a profile that is turned off on the server is still found, and it says why it cannot be
  installed,
- the PIN of a profile is checked when the profile is installed, and the wrong PIN is
  refused,
- the PIN of a profile is checked again on every job, and a job without the PIN is
  refused with 401,
- the client scans a server that is not there, and it says how to check it,
- the client scans a server that is there, and it shows the profiles of it,
- both dashboards are looked at in a browser, and they are whole and clean.

**A bug that was found and fixed:** the window of the PIN of the client did not go away
when it was closed. The reason was that the CSS of the window said `display: grid`, and
that won over the `hidden` of the element. The rule `[hidden] { display: none !important; }`
was added to the CSS of the client.

**What was proved on the Windows binaries, under Wine:**

Wine is not Windows, but it runs the real `.exe` files, and it has the real path of
Windows, so it shows what is broken in the program itself.

- `rusty-server.exe` and `rusty-client.exe` start, and they are the Windows builds,
- the server puts its data in `C:\ProgramData\rusty-printer`, the real Windows path,
- the dashboard of the server answers on `http://127.0.0.1:47640/`, and it says the
  address of the machine,
- the dashboard of the client answers on `http://127.0.0.1:47641/`,
- the client pairs with the server, and the fingerprint is pinned,
- the profiles of the server are seen by the client,
- a job is sent from the client to the server and it is accepted and it is put in the line,
- the job waits with the reason right: "the printer 'X' is not on this machine",
- `SumatraPDF.exe` of the package starts and it says its version (3.6.1),
- the server finds `SumatraPDF.exe` next to itself and says so when it starts.

**A bug that was found and fixed here:** the folder of the client was
`%ProgramData%\RustyPrinter` and the folder of the server was `%ProgramData%\rusty-printer`.
Windows does not tell the small letters from the big ones, so the two programs were in the
same folder. The name of the client is now the same as the one of the server.

**What is not proved yet:** the icon of the corner of the screen, the printers of Windows
and the paper coming out of the printer need a real Windows machine with a real printer.
Wine has no print system, so the printing itself could not be done there.

### S09/S10 — the dashboard and the tray of the server and of the client

The program is not a program of a command line any more. It opens its dashboard in the
browser of the person, and it puts an icon in the corner of the screen. The dashboard is
the door to the program while it is open, and the icon is the door to the dashboard while
the dashboard is closed. Closing the dashboard loses nothing: the profiles, the printers,
the servers, the PINs and the line are all written down on the disk.

**The server** (`http://127.0.0.1:47640/`):

- a grid of the profiles, and a button to make one when there is none,
- a profile has a name of its own, a printer of the machine, and a PIN that is not needed,
- a printer cannot be the printer of two profiles, and the server says which profile has it,
- a profile can be turned off and on, its printer can be changed, and it can be taken away,
- the address of the machine of the server is on the dashboard, so the address to give to a
  client is right there,
- the tray has the list of the profiles, the number of the documents that wait for each of
  them, a click that turns a profile off or on at once, a button for the dashboard and a
  button to go out of the server for good.

**The client** (`http://127.0.0.1:47641/`):

- the address of a server is typed in, and the server is scanned,
- a server that is not there says so, and it says how to check it,
- a server that is there without a profile says so, and it says who to ask,
- a server that is there with profiles shows them, and the PIN of a profile is asked for
  when it has one,
- the printer of a profile is named `[IP]-[ProfileName]-Rusty`, and it gets `-1`, `-2` and
  so on when that name is taken already,
- a profile that is turned off on the server cannot be installed, and the reason is said,
- the printers that are installed are on the dashboard, with the line of each of them on the
  server, and with the button to open the settings of the printer of Windows,
- the tray has the profiles that are installed, the line of each of them, a click that opens
  the settings of the printer of it, a button for the dashboard and a button to go out of
  the client for good.

**The new crate `rusty-tray`** holds the icon of the corner of the screen, so the server and
the client share it. It is only made on Windows; on the other machines there is no icon and
the dashboard is the only door.

**What is proved:** `cargo build --workspace` and `cargo test --workspace` are green. The
windows of the tray and the printers of Windows are not proved yet, because that needs a
real Windows machine.

### S07 — the printer of the person: the documents of PC2 come out of a real printer of PC1

Before, the documents of PC2 always came out of the printer of the test, that is a printer
that the run makes on a port that is a path to a file. That is good for the proof, but it is
not the real thing: the paper of a printer of a person never comes out.

Now there is a second way to run PC1, `pc1-choose.cmd`. The window asks for the PIN and then
shows the printers of the machine, with the number of each one and the driver of it. The
number of the printer that the documents of PC2 are to be printed on is typed, or the name of
it. A profile is made for that printer, so the server sends the documents of PC2 straight to
it, and the printer prints them on paper.

The printer of the person is used as it is:

- no port of the test is made for it,
- it is not changed in any way,
- and it is **never taken away at the end of the run**. Only a printer that the run made is
  taken away. That is what the variable `$printerIsOurs` says, and the cleaning up looks at
  it before it removes anything.

The proof of the print is then the queue of the printer. The window of PC1 watches the queue
and says when the document of PC2 went into it, with the name of the job and its size. The
file `the-document-of-pc2.pdf` is only made by the run with the printer of the test, because
only that one prints into a file.

The list of the printers was tried with a list made up, and the choosing of the number and of
the name was tried with it: a number that is good, a name that is good, `0` for the printer
of the test, and a number that is not there, which is refused and says so.

### S07 — the print by the person: a browser or Word, with the printer that the window of PC2 shows

The acceptance of S07 needs a print from a browser and a print from Word. A run of the
program cannot prove that: the document would come from the program itself. So there is a new
way to run PC2, `pc2-manual.cmd`, and the print is done by the person.

1. On PC1 `pc1.cmd` is run as an administrator. It waits and it says `THE SERVER IS RUNNING`,
   and it shows the name of the printer of the test.
2. On PC2 `pc2-manual.cmd` is run as an administrator. It shows the name of the printer in
   big letters, and it waits for the document of the person.
3. The person prints from the browser or from Word, with that printer.
4. The run of PC2 sees the document come in and goes on. The run of PC1 says
   `THE DOCUMENT OF PC2 CAME OUT OF THE PRINTER`.
5. On PC1 the key `S` is pressed. The printer of the test and its port are taken away, and
   the document that came out of the printer is kept as `the-document-of-pc2.pdf`.

The name of the application that made the print is read out of the document itself, out of
the `/Producer` and the `/Creator` of the PDF. So the report says whether the print came out
of a browser or out of Word, and it does not have to be told.

One thing was found while this was tried: the name of the application has to be looked for
before the name of the driver. The driver of the printer is `Microsoft Print To PDF`, and it
writes its own name in every document it makes. So when the driver is looked for first, it
is found in every document, and the name of the application is never found. It was tried with
three documents made up, one of a browser, one of Word and one of the driver alone, and the
name of the browser and the name of Word are found.

### S07 — the run now says what it proved of the acceptance, and the print is proved by the file itself

Two things were wrong with the run, and both of them made the round of trying go on for
nothing.

The first one: the run said `PASSED` while it had proved nothing about the print itself.
The state of the job on the server says that the server took the document and printed it.
That is not the same thing as the document being on the paper of the printer. There was no
proof of that at all. Now there is one: the port of the printer of PC1 is a path to a file,
and the driver of the printer writes the PDF into that file. So the file is watched while the
server runs, and at the end of the run it is looked at: it has to be a PDF, and it has to
have some weight. The check is called `the document of PC2 comes out of the printer as a
PDF`. A copy of the document is kept as `PC1-SERVER/result/the-document-of-pc2.pdf`, so the
proof is there to be looked at and to be sent.

The second one: the run never said how much of the acceptance of S07 was done. Now both
machines end with a part that says **the acceptance of S07**, and for every item it says
whether this run proved it, and what the proof is. A thing that this run did not prove is
said as `not proved`, and not as `done`. So the next run is a known thing and not another
round of trying.

Three checks are new:

- `the document of PC2 comes out of the printer as a PDF` (PC1)
- `the printers of the user are untouched` (PC1 and PC2): the list of the printers of the
  machine is written down before the run, and it is compared with the list at the end. The
  printer of the run is the only one that is allowed to come or to go.
- `the file in the port of the profile is a PDF` (PC2): the file of the spool is watched for
  a short time and the first one that is there is taken, and a copy of it is kept as
  `the-print-of-pc2.pdf`. The service takes the file away as soon as it has sent it to the
  server, so it is often gone before the run gets to it.

And when the server of PC1 is not found on the network, the run of PC2 says so, and it says
what to check, and it stops. Before, that looked the same as a fault of the product, and
that is a long search with nothing to show at the end.

### S07 — the third turn of PC2 died without a word, and now it cannot die without a word

The run of PC1 was good again. The run of PC2 did three turns, and the first two passed. The
third turn died, and the window of the command closed on its own.

Two things were found about it.

The window closing on its own was not a fault: `pc2-repeat.cmd` had no `pause` at the end, so
the window closed when the run was over. There is a `pause` now, so the words of the run can
be read.

The third turn died before its first word: there was no report of the turn at all, and no
folder of the turn in the files that were sent. Four things are done about it:

1. The folder of the turn and the time of the start are written by the run before the turn
   is even started. The report of the turn is written at the first line of the turn. So a
   turn that dies at its first line still leaves a mark behind.
2. The turn runs in a process of its own, and everything it says is written in the file
   `console.txt` and `console.err`. The last words of a turn that dies are then to be seen.
3. The version of Windows is asked for without the service of WMI. `Get-CimInstance` talks
   to WMI, and when WMI is busy it can take the whole process of the run down with it: the
   process goes without a word, without an error and without a report.
4. The hook of the keys Ctrl+C is put in a try of its own. `Add-Type` throws when it fails,
   and the throw was not caught by anything, so the process went down the same way.

One fault of the script was found while the arguments of a turn were looked at. PowerShell
does not run the body of a script when an argument is given two times: it says that the
argument is given more than once, and it stops before the first line of the script. The
address and the profile of the turn were put in the list of the arguments a second time when
the turn after the first one read them from the turn before it. There is a helper now,
`Add-Argument`, that takes the argument out of the list before it puts it in again. It was
tried with a list that had the same argument three times, and there was no argument twice in
the list afterwards.

### S07 — the run of many turns says what happened, even when it is cut in the middle

The run of PC1 was good: six checks passed, the run was stopped with the key S, and the
printer of the test and its port were taken away. The file `checks.txt` was there.

The run of PC2 did three turns. The first turn passed, and the second turn passed too. The
second turn kept the file of the configuration and did not pair again, and it read the list
of the servers and saw that the client was paired. The third turn failed, but nothing of it
was sent, so there was no way to see what went wrong.

Two things are done about this:

1. The summary is written after every turn, and not only at the end of the whole run. So a
   run that is cut in the middle still says how far it got and which turn was the one that
   did not pass. The reason of the failure is written with it, and it says which checks
   did not pass.
2. The verdict of every turn is written in `result/verdicts.txt`, which is one small file.
   The folders of the turns are big, and a person does not always send all of them.

One fault of the script was found while the reading of the summary was tried with a run
that was made up. A property of an object is not read in a string with a dollar in front of
it: `"$row.Why"` gives the object and the word `.Why`, and not the value of the property.
The value is read with `"$($row.Why)"`.

### S07 — the run of PC1 was cut in the middle, and now the proof of it stays

The run of PC2 was good again: nine checks passed, the service stop gave the exit code 0,
and the file of the run had the id of the profile in it.

The run of PC1 was not finished. The report stopped at "the server is running. Leave this
window open.", and there was no part with the checks and no verdict. The window had been
closed with the key of the mouse, so the part of the script that runs at the end was never
run. The printer of the test and its port were still on the machine, and the PDF of the
print was still in the folder of the run.

Three things are done about this:

1. The summary of the checks is written in `checks.txt` after every check, and not only at
   the end of the run. So the file says how the run is going on at every moment, and it is
   there even when the window was closed in the middle.
2. The port of the test is taken away and made again every run. The port is a path to a
   file, and the file is deleted at the end of a run, so a port that is left over points to
   a file that is not there any more. The printer of the test was already taken away and
   made again.
3. The flag of the run is now `$script:ok` everywhere. A function in PowerShell does not
   see the variables of the script around it on its own, so the summary of the checks read
   an empty flag and every run would have said FAILED.

### S07 — the fix of the service works on a real machine

The run of PC1 gave six checks that passed and the run of PC2 gave nine checks that passed,
and the whole loop worked: the client pairs with the server, the printer is installed, a
document that was printed with Word goes to the server, and the server says `job 1: done`
with the reason that SumatraPDF finished with the exit code 0.

The service of PC2 stopped by itself no longer happens. The service stop gave the exit code
0 this time, and not the error 1052. So the fix of the function of the service was right:
the function goes back at once, and the running service says that it takes a stop.

The log of the service shows the whole way of the document: the service watches one profile,
the document is taken and waits to be sent, and the document is sent as the job 1.

One small fault was found in the run of many turns: the id of the profile was written in the
file of the run only when the person gave the profile. The profile normally comes from the
server, so the id was never written, and the turns after the first one could not use it. The
id is now written after the profile is known, and not before.

### S07 — the run of PC2 can be done many times in a row

One turn of the run proves that the program works once. A fault that comes and goes, like the
service that stopped by itself, is only seen when the run is done more than once. So there is
a new script, `PC2-CLIENT/pc2-repeat.cmd`, that does three turns in a row and says at the
end how many of them passed.

The PIN is asked for once and is used for every turn. It is never written in a file.

After the first turn the file of the configuration of the client is kept, so the turns after
the first one do not take the time of the pairing again. The pairing of the later turns is
checked by reading the list of the servers, and the line of the server of PC1 has to say that
the client is paired with it. When a turn does not pair, the next turn pairs again.

The result of every turn is in a folder of its own under `result`: `run-01`, `run-02`, and so
on. The summary is in `result/summary.txt`, and it says for every turn whether it passed and
which checks did not pass.

The log of the service is taken away at the start of every turn, so the log of a turn is the
log of that turn and not the log of the turn before it.

The scripts were checked with the parser of PowerShell 7.4.6, and the reading of the report
was checked with a report that has a check that did not pass and a check that was not done.

### S07 — the service of PC2 stopped by itself, and the reason was the rule of Microsoft

The service of Windows was running, and then it was gone without anybody asking it to stop,
and the manager of Windows gave the error 1052 when the run wanted to stop it.

The reason was the function of the service. It stayed in a loop of waiting, and the book of
Microsoft says that this function has to go back within about thirty seconds. A function
that waits looks like a service that does not answer, and the manager stops such a service
after a while. The service ran from 14:28:38 and was gone around 14:28:52, and thirty
seconds is about right.

The function of the service now goes back at once, after it has said that the service is
running. The work of the service is done by the caller of that function, in a thread of its
own, and that thread watches the flag of the stop.

A running service says now that it takes a stop, with `dwControlsAccepted`. The manager only
sends the stop to a service that says it takes one, and a service that does not say it takes
a stop cannot be stopped with a stop.

The package was made again: 4514406 bytes, sha256
`fe2d933436552ff21e605f6395204a28aad752c73254685ac1d812535b2416a1`.

### S07 — both machines passed, and the service stopped by itself

PC1 passed its six checks. PC2 passed its nine checks, the service of Windows started and
ran, the document was printed to the printer of the profile, and the server of PC1 said
`job 1: done`, so the document really went through the printer and came out at the other
side.

One thing went wrong at the end of the run of PC2: the service of Windows was not there any
more when the run wanted to stop it, and the manager of Windows gave the error 1052. The
service had stopped by itself between the job and the end of the run.

The reason was not written down anywhere, because the log of the service was only copied
into the folder of the run when something went wrong, and the run of PC2 passed. The log of
the service is copied now, always. A fault that made the program fall apart is written in
the log of the service too, with the place of the fault and the text of it. The stop of the
service now says what it says, and the error 1052 is not counted as a fault, because a
service that stopped by itself is not a fault of the stop.

The package was made again: 4514767 bytes, sha256
`6bd6b37ea057a30a1b3f2cd4f59d9f821dc204ade15c86eca9d1938b806b3927`.

### S07 — the service of PC2 was broken by the order of the calls

The log of the service of PC2 said:

```
the service 'rusty-printer-client' is starting
the service cannot register its handler: the error is 3221225477
```

3221225477 is 0xC0000005, and that is the error of a program that touched memory that was
not its own. The reason was the order of the calls.

`RegisterServiceCtrlHandlerExW` was called before `StartServiceCtrlDispatcherW`. The book of
Microsoft says the other way around: the dispatcher connects the program to the manager, the
manager calls the function of the service, and that function registers the handler. A
handler that is registered before the dispatcher makes the manager fail with 0xC0000005, and
then the person who tried to start the service gets the error 1053.

The order is now the one of the book: the dispatcher first, the handler inside the function
of the service. The handler also answers the interrogate of the manager now, because a
service that does not answer the interrogate looks like a service that is hung. The state of
the service is kept in an atomic pointer, because the handler runs in a thread of the manager
and the function of the service runs in a thread of the program.

The code of the error was also taken at the wrong place: `GetLastError()` was called after
`CloseServiceHandle`, and closing a handle changes the last error of the system, so the code
of the fault was the code of the closing. The code is taken before the handles are closed
now.

The name of the printer is right now: the run of PC2 says
`the printer 'rusty-printer-test' is installed`.

The package was made again: 4513764 bytes, sha256
`f63790f68ab98b94a84a07dc96ef4a799543b3c7649e8d9fad0ea9b3071a3d3a`.

### S07 — the service of PC2 did not start, and the printer was never taken away

PC1 passed all six checks. PC2 got as far as pairing, reading the profiles and installing the
printer, and then two things went wrong.

**The name of the printer that was written down was the path of the port.** The script of the
install says three things: the word `PRINTER_OK`, the name of the printer, and the name of the
port. The name and the port were taken by comparing them with the names that were asked for,
and the name of the printer was the name that was asked for, so the name of the port was taken
for the name of the printer. The name of the port is a path, and a path has a backslash in it,
and Windows does not allow a backslash in the name of a printer. So `remove-profile` refused
to take the printer away, and the run said that the printer was still there. The name and the
port are now taken by the place they have in the list.

**The service did not start, and the manager of Windows gave the error 1053.** The error 1053
says that the service did not answer the request to start in time. The reason was that
`println!` was called in a service of Windows: a service has no screen, and `println!` panics
when it cannot write, and a panic kills the service. Every text of the service is now written
in the file of the log first, and the standard output is only written when it is there. The
wait hint of the service is now thirty seconds, because a wait hint of zero says to the
manager of Windows that the service gave up at once. The service writes its own steps in the
log of the client, and the run copies that log in the folder of the run, so a service that
does not come up says why.

The run of PC2 waits thirty seconds for the service, and not ten, because the manager of
Windows waits thirty seconds itself.

The client is now built for Windows here, with
`cargo build --release --target x86_64-pc-windows-gnu`. The code of Windows is behind a
`#[cfg(windows)]`, and it was never compiled on this machine, so the fault of the panic was
never seen. 76 tests pass.

The package was made again: 4502692 bytes, sha256
`1be0b799b8f30326b425d8b6247809045ea25cdab96dd26b21f4d20080b9c474`.

### S07 — the calls of the programs had no code of the exit

The run on PC1 came to the PIN of the server and stopped there. The check said `the PIN of
the server is set` is `no`, and the report did not say a single word about what the server
said.

**`Start-Process -PassThru` has no code of the exit for a program that was quick.** The
object of the process gives back nothing when the program was gone before the run asked for
it, and `nothing -eq 0` is false. So a call that worked looked like a call that failed. The
same was in PC2, so the pairing of the client would have failed there too.

Every call of a program is now made in a job of the PowerShell, and the code of the exit is
written in a file by the job and read by the run. The job also has the time of the call, so a
program that hangs is stopped and the step is told that it failed. The test of this:

```
exit 0 -> code 0
exit 3 -> code 3 err 'boom'
sleep -> code 124
```

What a program says is now in the report, so a call that fails says why it failed.

The server of PC1 still runs in the background, so it keeps `Start-Process` with a file of
the log. The window is hidden only on Windows, where the option exists, because the
PowerShell 5.1 of Windows does not know the variable `$IsWindows` of the PowerShell 6.

The package was made again: 4500009 bytes, sha256
`60208c23eaac20d79284cab43e268d9c0594d4583973119648b56a50d61f0065`.

### S07 — the port of the test was never really made on PC1

The run on PC1 stopped at the port of the test and never came to PC2. The report said
`the port is made: System.Collections.Hashtable.Value`, which is not a value of a port but
the name of a member of a hashtable, and the check of the port said `no`.

Three things were wrong, and all three were in the script and not on the machine.

**A job of the PowerShell does not see the variables of the run.** The script of the work is
taken apart and put together again in the job, so `$portName` was empty inside the job. So
`Add-PrinterPort` was called with an empty name, and `Get-PrinterPort` was asked for a name
that was not there. The port was never made, and the check of the port could never pass. Every
call that needs a value now gets it with `-ArgumentList`, and the helper takes them.

**The value of the answer was put in the text without brackets.** `"$made.Value"` shows the
name of the member and not the value. It is `"$($made.Value)"` now. Every message of the run
that shows the answer of a call was wrong in the same way, and all of them are fixed.

**An empty answer is not the same as nothing.** The helper now gives back the object of the
work as well as its text, and a call that looks for a port or a printer gives back nothing
when there is none. Before that, the check of the port said `yes` and the line under it said
`no` in the same run.

Also: PC1 never started the print spooler of Windows, and a print system with a stopped
spooler gives back an empty list of ports and an empty list of printers. The spooler is
started now, and the run says which one it is. When the port is not there after all, the run
says which ports are there, so the next run has something to look at.

The SumatraPDF next to the script is not deleted at the end of the run any more. It is
downloaded once and used by every run.

The package was made again: 4499142 bytes, sha256
`04bdc67a9bf081470f3f9432fc05352d8321e1d4c157ba55776b5cc13f749fd6`.

### S07 — the run of PC1 and PC2 that always comes to its end

The fourth run on the two real Windows machines was cut in the middle with the keys Ctrl+C,
because the call of the print system of Windows waited more than a minute. Two things came out
of that, and both are fixed now.

**PC1 stops the server and cleans up when the keys Ctrl+C are used.** The keys do not cut the
run in the middle any more: the run sees them in the next moment, stops the server, takes the
printer of the test and its port away, and deletes the old files of the last run — the data of
the server with its certificate and its profiles, the PDF of the test, and the SumatraPDF that
was downloaded. So the next run starts from nothing and the old files cannot get in the way.
The key S stops the server too. The switch `-KeepData` keeps the data of the run.

**PC2 has a time on everything, and the steps go one after the other.** Every call of the
client has a time of its own (`-TimeoutSeconds`, 120 seconds by default), and every call of
the print system of Windows runs in a job of the PowerShell with a time (45 seconds, or 180
for the part of Windows that can be switched on). A call that does not come back is stopped
and the step is said to have failed.

A step that fails does not take the whole run down any more. The steps that cannot work
without it are skipped, the rest is still done, the run always comes to its end and always
says its verdict. The steps that were skipped are said out loud under
`these steps of the run were skipped:`.

Both runs have the verdict from the list of the checks now, so a run that was cut in the
middle says FAILED and says what was not done.

The package was made again: 4498334 bytes, sha256
`3b6de713ada3d447d63c380eb1918f1b9dccbcc47cac1d57c447ad846d0fec9a`.

### S07 — the fourth run on two real Windows machines: the verdict was a lie

The fourth run said `the result is: PASSED` while it had done almost nothing. The reason was
that the verdict was one flag, and the run was cut in the middle with the keys Ctrl+C. The
block `finally` still runs after that, and the flag was still true. So a run that was cut
after the print spooler was started said PASSED, even though the printer was never installed
and no document was ever printed.

The verdict comes from a list of checks now, and every check of the acceptance has to be
there and has to have passed. The checks that were never done are said out loud, and the
run says FAILED when there is one.

Two other things were wrong in that run:

1. **The print spooler of Windows was stopped** on PC2. That is why the list of the drivers
   was empty in the earlier runs. The run starts the spooler now, and waits a moment for the
   print system to come up.
2. **The call of the print system of Windows could wait forever.** `Get-Printer` hung for
   more than a minute on that machine. The calls of the print system go into a job of the
   PowerShell with a time now, in the script and in the installer of the printer, so a run
   that hangs is a run that is stopped and not a run that waits forever.

Also: the variable that holds the folder of the result was used for the answer of
`Enable-WindowsOptionalFeature` as well, and that overwrote it.

The package was made again: 4493520 bytes, sha256
`867d31759dd83f0c8e9fdebe1eda35a670a14ee2ed8d762fda72f7a3b01700a4`.

### S07 — the third run on two real Windows machines

The third run was much better: the path of the configuration was right, the pairing worked,
the profiles were read, and the run said `the result is: FAILED` instead of a false `PASSED`.
Two things were still wrong:

1. **`service start` failed with the error 1053.** That error means the Service Control
   Manager never got the answer that the service is alive. The cause was that the function of
   the service returned right after it had said that the service is running, and the manager
   says a service whose function has returned is not running. The function of the service now
   waits until the service is asked to stop.
2. **The driver `Microsoft Print To PDF` was not on PC2.** The list of the drivers of that
   machine was empty, and the part of Windows that has the driver was already `Enabled`, so
   the driver was there in the machine but not registered in the print system. The installer
   now registers the driver with `Add-PrinterDriver`, puts the file of the driver in the print
   system with `pnputil`, and looks for the printer that Windows brings itself. The script
   starts the print spooler of Windows when it is not running, because without it the list of
   the drivers is empty and no printer can be made at all.

Also: the service waits for the server instead of giving up at once, and the run says clearly
when the machine does not have the driver it needs.

The package was made again: 4491732 bytes, sha256
`a9325f6b9bdeb70336b0bbde88dd73f6f98f816a67e43cbebf5a1d3f35fe8272`.

### S07 — the second run on two real Windows machines

The second run showed that the printer, the pairing and the profiles were right, and that five
things were wrong:

1. **The script used the old path of the configuration.** It used
   `%ProgramData%\rusty-printer\client.toml`, while the program uses
   `%ProgramData%\RustyPrinter\client\client.toml` since D-009. So the service read a
   configuration that was not there, and it had nothing to watch.
2. **The driver `Microsoft Print To PDF` was not on PC2.** The list of the drivers of that
   machine was empty, because the part of Windows that has it was switched off. The
   installation of the printer now switches that part on, and the script says so out loud
   when the machine has to be started again.
3. **A service of the earlier run was still there.** It pointed at a program that was not on
   the machine any more, so `service start` failed with the error 2. The run now takes the
   service of an earlier run away first.
4. **The print with Word failed with "This is not a valid number".** The name of the printer
   was given to `PrintOut` as the third argument, and that argument is the range of the
   pages. The printer is now put as the active printer of Word, and `PrintOut` is called
   without arguments.
5. **The number of the job was guessed to be 1.** The server gave the error 404, because the
   job was never made: the printer was not there, so no document came out of it. The service
   now writes what it does in `%ProgramData%\RustyPrinter\client\client.log`, and the run
   reads the number of the job from there.

Also: the service now talks to the Service Control Manager of Windows **before** it touches
the network, because the manager waits only a short while for the answer. The `stop` of a
service that is not running is not a fault any more, and the same goes for the taking away
of a service that is not there.

The package was made again: 4489894 bytes, sha256
`905dab6a083b19fe811f76b82c4d1f85b94bd63ec2e74b7c054d178084de0cb9`.

### S07 — the first run on two real Windows machines

The first run of the package over two machines (Windows 10 build 19045 on both) showed that
the printer, the port, the pairing and the profiles were all right, and that four things were
wrong:

1. `service status` failed with the error 124. The call `QueryServiceStatusEx` was made with
   a level that does not exist. The plain `QueryServiceStatus` is used now.
2. The service was not a real Windows service: the program never called
   `StartServiceCtrlDispatcherW`, so the Service Control Manager could not start it or stop
   it. The dispatcher, the handler of the control, and the commands `service start` and
   `service stop` are there now.
3. Notepad refused to print, with the dialog that the name of the file or the folder is not
   right. The name of the printer of the test had a space in it, and `notepad /PT` reads the
   name of the printer as two names. The name has no space in it now, and the arguments are
   put between quotes.
4. The run said `the result is: PASSED` while it had failed, because the verdict did not
   depend on the job on the server. It depends on it now.

The package was made again: 4487376 bytes, sha256
`afbb03cce7e4c8109d7f307da52726d282bb58f29f61ac5fd1bfeba9e58595b6`.

### S07 — the client service: the code is done and green

`crates/rusty-client/src/{spool_watcher.rs,service.rs,uploader.rs,installer.rs,installed.rs,windows_service.rs,commands_s07.rs}`
are written, and the command line of BLUEPRINT §5.6 is there:

```text
rusty-client install-profile <server> <profile> --name "rusty-printer kasir"
rusty-client remove-profile <server> <profile>
rusty-client service install | uninstall | status | run
```

The Windows service is registered with the API of Windows directly (`CreateServiceW`,
`OpenSCManagerW`, `OpenServiceW`, `DeleteService`, `QueryServiceStatusEx`), and not with
`sc.exe` or with the cmdlets of PowerShell. The dependency `windows-sys` is only for the
target `cfg(windows)`. The reason is in `docs/DECISIONS.md` D-008.

The rules of §5.6 are checked in the code: the port is inside the spool and nowhere else, the
port is the file `out.pdf` of the profile, it ends with `.pdf`, the driver is *Microsoft Print
To PDF*, the id of the profile has no control character and no `..` in it, and **the printers
of the user are never touched** — the removal takes the port away by the exact path that was
written down when it was made.

8 end-to-end tests were added in `crates/rusty-client/tests/e2e_s07.rs`, against a real server
of the product. The whole workspace is green: 277 tests, `cargo fmt` clean, and `cargo clippy
-- -D warnings` clean **on Linux and on `x86_64-pc-windows-gnu`**.

The faults that were found on the way: an address of IPv6 was cut into a port, `Path::ends_with`
was used as if it were a suffix, the job of the server was already `done` when the test looked
at it, and a profile id of `..` walked out of its own folder.

**Still open:** the acceptance on a real Windows — the printer in *Devices and Printers*, a
print from Word and from a browser on Win10 and Win11, two profiles at the same time, the
service that starts by itself after a restart, and the removal that leaves the printers of the
user alone.

### S06 — the checklist of what has been reached

`docs/CHECKLIST.md` is new. It says what works, what was proven on a real Windows machine, and
what is still open, with the reason for each thing that is still open.

S06 is marked as **DONE** in `BLUEPRINT.md`, in `handoff/BACKLOG.md` (BL-007) and in
`docs/PROGRESS.md`.

The last run of the client says `the result is: PASSED`. It was the third run over two
machines, and it was the first one where the three fixes of the previous round were seen
working:

- the token of the client is masked in the report: `token = "******"`,
- the list of the printers of the machine is said as names and ports, and not as the whole
  answer of the CLI,
- the discovery is tried again at the address of the server, and the datagram goes to that one
  server and not as a broadcast. It found nothing, because the port of UDP 47632 is closed on
  the way out of the network, but the try itself is proven to happen.

### S06 — the run over two machines PASSED

The second run of PC2 says `the result is: PASSED`. The pairing, the pinning of the
certificate, the reading of the profiles, the refusal of a document that is not a PDF, the
refusal of a wrong PIN, the sending, the print, the state of the job, and the refusal of a
server whose certificate is not the one that is pinned — all of it over the real network,
between two real Windows machines.

The print really came out on PC1: `printed.pdf` is 601628 bytes, the header is `%PDF-1.7`,
and the producer is `Microsoft: Print To PDF`.

The discovery found nothing. The address of PC1 is `19.77.27.119`, a public address of a
tunnel, so the two machines are not in the same network, and a broadcast does not cross
that. It cannot be made to work, and it is not a failure of the run.

What was fixed because of that run:

- the discovery is tried again at the address of PC1, and the datagram goes to that one
  server and not as a broadcast.
- the token of the client is masked in the report.
- the list of the printers of the machine is said as names and ports, and not as the whole
  answer of the CLI.

### S06 — the first run over two machines

PC2 failed on the discovery only. Everything else passed over the real network: the
pairing, the pinning of the certificate, the profiles, the refusal of a document that is not
a PDF, the refusal of a wrong PIN, the sending, the job going to `done`, and the refusal of
a server whose certificate is not the one that is pinned.

The print really came out on PC1: `printed.pdf` is 601628 bytes, the header is `%PDF-1.7`,
and the producer is `Microsoft: Print To PDF`.

**The reason of the failure is the network, not the code.** The address of PC1 was
`19.77.27.119`, a public address of a tunnel, so the two machines were not in the same
network. A broadcast datagram does not go out of the network of the machine, so the
discovery cannot work between two networks.

What was changed because of that run:

- `pc1.cmd` makes the two rules of the firewall itself, when it runs as administrator.
- `pc1.cmd` shows the private address of the machine first, and not the public one of a
  tunnel.
- `pc2.cmd` gives the address of PC1 to the discovery as well, so the datagram goes to that
  one server and not as a broadcast.
- the discovery that finds nothing is a warning and not a failure of the run.
- the list of the printers of the machine is written to a file, because one line of it at a
  time in the report was 250 lines of noise.

### S06 — the run over two machines asks for almost nothing

PC2 no longer asks for the address of PC1 and for the id of the profile. The address comes
from the answer of the discovery, and the id of the profile comes from the server after the
pairing. PC1 downloads SumatraPDF by itself when it is not next to `pc1.cmd`, and checks the
sha256 of the file.

**The PIN is the only thing a person gives**, on both machines. It is the trust of the
pairing, so it is not written down anywhere:

- it is not in `pc1-info.txt`,
- it is not in `report.txt`, the arguments of the client are masked,
- it is asked for with `Read-Host -AsSecureString`, so it does not show on the screen.

### S06 — the package for the run over two machines is ready

`/home/ubuntu/azalea-projects/s06-two-pc.zip` (4384471 bytes, sha256
`7e3121c18bca2aa23560b366bc9dac0f0d3b541748e3f6e3c7e31088c166c40d`), built by
`tools/s06/two-pc/make-package.sh`.

The two machines are in two folders, so the files of one are never in the folder of the
other:

```text
PC1-SERVER\   rusty-server.exe, rusty-cli.exe, pc1.cmd, README-PC1.md
PC2-CLIENT\   rusty-client.exe, pc2.cmd, README-PC2.md
```

`pc1.cmd` sets the PIN, makes the printer of the test on a file port, makes a profile,
starts the server on the port 47631 with the discovery on 47632, and writes
`result\pc1-info.txt` with the address of PC1, the PIN, the id of the profile and the
fingerprint of the certificate. The server keeps running until the window is closed.

`pc2.cmd` finds the server of PC1 over UDP, pairs with it, writes the fingerprint and the
token, reads the profiles, refuses a document that is not a PDF, refuses a wrong PIN, sends
the document with two copies, waits for the job to be done, and refuses a server whose
certificate is not the one that is pinned.

The client got one option for this: `--broadcast <ip>`. The global broadcast address
`255.255.255.255` is refused by a lot of the routers, and the broadcast address of the
network of the machine itself goes through much more often. It can be given more than once,
and the global one is always tried as well. There is a test for it.

PowerShell 7.4.6 is on the build machine now, so the scripts are parsed before they are
sent: `tools/check-ps-syntax.ps1` says all three scripts of S06 are right.

### S06 — the second run on a real Windows PASSED

Windows 10.0.19045. Every check was green and the report ended with `the result is: PASSED`.

The print really came out: 603362 bytes, `%PDF`, producer *Microsoft: Print To PDF*, 2 pages
of A4. The cancel of a job of a printer that is not there worked too, and the document of that
job was not lost — it is still in the spool.

The only thing left was noise in the report: PowerShell 5.1 wraps what a program writes on
its error stream into an error record, so the messages of the client that were meant to be
refused showed up as if the script had failed. The script now runs the client with
`Start-Process` and reads the two streams as they are.

S06 is DONE.

### S06 — the first run on a real Windows found two faults

Windows 10 build 19045. The whole way of the client was green: the discovery found the
server, the pairing wrote the fingerprint and the token, the profiles came back, the
document that is not a PDF was refused, the wrong PIN was refused, the document came out of
the printer (603362 bytes, `%PDF`), the state of the job was `done`, and the server whose
certificate was not the one that is pinned was refused.

Two faults:

1. **The cancel of a job got a `409`.** The worker takes the job of a printer that is not
   there right away, so the cancel comes while the job is `printing`, and a print that has
   started cannot be stopped. The client gave up at once. Now the client tries again for
   half a minute. There is a test for it.
2. **The script threw at the end.** `Get-Content` gives nothing at all for a file that is
   empty, and then `.Trim()` on that nothing throws. It was the file of the error of the
   client, and the client was right. Now the script checks for nothing before it uses it.

The package is built again:
`/home/ubuntu/azalea-projects/s06-client.zip` (4373176 bytes, sha256
`2cba32fdda05016602cff70fc30dbcf520af0690c72d02dc81ad8f56776fd965`).

### S06 — the package for the Windows run is ready

`/home/ubuntu/azalea-projects/s06-client.zip` (4369503 bytes, sha256
`ca9272128bc990cc07455f0ce27605388e1379bd8af0a17b88e3a47a4ec9c21b`), built by
`tools/s06/make-package.sh`.

It has `rusty-server.exe`, `rusty-client.exe`, `rusty-cli.exe`, `run-s06.cmd`,
`run-s06.ps1` and `README-WINDOWS.md`. SumatraPDF is not in it (GPLv3), and the run fetches
it itself and checks the hash of the file.

The run does the whole way of the client on a real Windows: the discovery finds the server,
the pairing pins the fingerprint of the certificate, the profiles come back, a document that
is not a PDF is refused before it goes out, a wrong PIN is refused, the document is sent and
the PDF comes out of the printer of the test, the state of the job is `done`, a job of a
printer that is not there is canceled, and **a server whose certificate is not the one that
is pinned is refused**.

The server got two options for this: `--port` and `--discovery-port`. Before this the port of
the API was fixed, so the `-Port` of the script of S05 was a lie.

### S06 — the client core: discover, pair, upload

The client of the product is written and it is proven against the real server code.

- **`crates/rusty-client/src/discovery.rs`**: the datagram of UDP `RUSTY-DISCOVER` goes to the
  broadcast address and to the loopback, and the answers of the servers come back. The answer
  says the identity of the server, its name and the port of its API, and nothing else.
- **`crates/rusty-client/src/pairing.rs`**: the client asks what the server is, gives the PIN,
  and gets a token. The fingerprint of the certificate is pinned at that moment.
- **`crates/rusty-client/src/api_client.rs`**: the HTTPS calls, with the fingerprint of the
  certificate checked by hand in the verification of the certificate. A server whose
  certificate is not the one that is pinned is refused.
- **`crates/rusty-client/src/config.rs`**: the list of the servers the client knows, in TOML, in
  `%ProgramData%\rusty-printer\client.toml` on Windows.
- **`crates/rusty-client/src/main.rs`**: the command line.
- **`crates/rusty-server/src/discovery.rs`**: the answer of the server to the datagram.

The command line is `rusty-client cli <command>`: `discover`, `pair`, `servers`, `profiles`,
`send`, `job`, `cancel`.

**10 integration tests** against the real server with the real HTTPS and the real certificate,
and the whole loop by hand: the server on the machine, `discover` finds it, `pair` pairs and
pins the fingerprint, `send` sends the document, and the job goes `queued` and then `done` with
the document written by the fake backend.

One thing to know: the answer of `/api/v1/info` is read over a connection that does not check
the certificate, because that answer is the one that carries the fingerprint. The trust of the
client is the fingerprint and not the chain, so nothing is lost, but the fingerprint has to be
read over the wire once.

**The run on a real Windows is still open**, and it is the part that only a Windows shows: the
discovery over UDP between two machines, the file of the configuration in `%ProgramData%`, and
the certificate of a server on another machine.

### BL-006 — S05 is DONE, the run on a real Windows PASSED

The fourth run of the package on Windows (10.0.19045) says `the result is: PASSED`.

- The PDF came out of the *Microsoft Print To PDF* printer: 602723 bytes, `%PDF` at the
  start, and `pdfinfo` says the producer is *Microsoft: Print To PDF*, that it has 2 pages of
  A4, which is the two copies of one page.
- The two jobs came out in the order they came in (07:24:29 and 07:24:31).
- The printer that is not there kept its job in the line, and it could be cancelled.
- The certificate was kept over the restart, and the job of before the restart was still
  there and was read with the token of the client that sent it.
- A client that is not the owner of a job got `403`, and that is the right answer.
- A body that is not a PDF → `415`, an option that is not known → `400`, a call without a
  token → `401`.
- The errors of the server and of the command line were empty, and the printer and the port
  of the test were removed at the end.

**S05 is DONE.** The four runs on Windows found four faults that no test on this machine
could have shown, and they are all fixed.

### BL-006 — the job of before the restart is read with the token of its own client

The third run on Windows got as far as the print: the PDF came out (602723 bytes, a real
`%PDF`), the two jobs came out in the order they came in, the printer that was not there
kept its job in the line and it could be cancelled, the certificate was kept over the
restart, and the three faults that have to fail did fail (`415`, `400`, `401`).

**One check was wrong and not the server.** After the restart the test paired again, got a
new client, and read the job of before the restart with the token of that new client. The
server answered `403`, and that is the right answer: a job belongs to the client that sent
it, and a new client has no right on it.

**The job was never gone.** The token of the client that sent it still works over the
restart, because the hash of the token is in the database and the database is on the disk.
This was proven on this machine: the old token reads the job with `200` after the restart,
and the new token gets `403`.

The test reads the job with the token of its own client now, and it also checks that a
client that is not the owner of the job gets `403`.

### BL-006 — the marks of the JSON survive the trip to the server

The second run on Windows got as far as the pairing and stopped at the first job: `400`,
*"the header X-Options is not right: key must be a string at line 1 column 2"*. The JSON of
the options came to the server as `{copies:2}`, without the marks.

**Windows PowerShell 5.1 takes the marks out of an argument of a program of the machine.**
The newer PowerShell does not do that, so the fault only shows up on Windows, and it cannot
be seen in the tests of this machine.

**The headers go into a file and curl reads them from there** (`-H "@file"`), so the JSON
comes to the server the way it was written. The body of the pairing goes into a file for the
same reason.

### BL-006 — the client of the API talks with curl now

The first run on Windows stopped at the first call to the API: *"An error occurred while
sending the request."* Everything before it worked (the printer on the file port, the PIN,
the two profiles, the server up, the fingerprint read from the disk).

**The transport of the client is `curl.exe` now,** and not `System.Net.Http`:

1. `System.Net.Http` of Windows PowerShell 5.1 (the .NET Framework) takes the proxy of the
   machine, so a call to `127.0.0.1` goes out to the proxy and comes back as a fault.
2. The .NET Framework of the machine does not have to know the cipher of the server.
3. When a call fails, curl says what went wrong with the TLS, so the fault is in the report
   and not a mystery.

**The trust of the certificate of the server is still the pinning:** the certificate of the
server is the only one that is trusted (`--cacert`), so the self-signed certificate is taken
because it is exactly that one. When the trust of the machine refuses it, the fingerprint of
the certificate is read from the wire and compared by hand, and only then is the call made
without the check of the chain.

**A fault of PowerShell was found on the way:** the star in an argument of a program of the
machine is a list of the files of the folder, so `--noproxy "*"` gave curl 136 names to
resolve and the call failed with *"Could not resolve host: docs"*. The host is given and not
the star now. The test `tools/s05/test-api-client.ps1` keeps that.

### BL-006 — the acceptance package for the Windows run

The package `/home/ubuntu/azalea-projects/s05-print.zip` (3245837 bytes, sha256
`afbaf57c3814afcd2acf3f8c89e8dcefaa11c5f53d1702f70bf9eab5bbe09a7d`) holds `run-s05.cmd` for
the automatic run and `README-WINDOWS.md` for the manual one, next to `rusty-server.exe` and
`rusty-cli.exe` (both built for Windows). The commit is `d6cb135`. The zip is built with the
same time in every file, so its hash is the same every time it is built. The build of the
package is a script of its own (`tools/s05/make-package.sh`), so it can be made again after
the zip is gone.

**Four faults were found before the package went to Windows,** by running the helpers of the
client against the real server on this machine:

1. The callback of the certificate was a script block of PowerShell, and it runs on a thread of
   .NET that has no runspace, so it failed with *"There is no Runspace available to run scripts
   in this thread"* and every call failed. It is a method of C# now, added with `Add-Type`.
2. The port of the API was a variable of the script that used the helpers, and not of the
   helpers, so the URL came out as port 443.
3. The body of the pairing was sent as `application/pdf`, and the server refused it with `415`.
4. `Get-Content` threw when the certificate was not there.

The helpers have their own test now (`tools/s05/test-api-client.ps1` for the parts that need
no server, and `tools/s05/test-api-live.ps1` for the parts that talk to a running server).

### BL-006 — the jobs of the server, the queue and the workers

S05 is done in the code, and it is proven by a run on this machine. A client sends a document
and the options, the server puts the job in the line of its profile, and a worker prints it.

**What was built** (`crates/rusty-server/src/`):

| file | what it is |
|---|---|
| `queue.rs` | the queue: one line per profile, the spool of the documents, the wait between two tries, the cleaning of the old documents |
| `worker.rs` | the worker of a profile: it takes one job at a time and prints it |
| `api.rs` | `POST /profiles/{id}/jobs`, `GET /jobs/{id}`, `DELETE /jobs/{id}` |
| `db.rs` | the table of the jobs, with `applied_json`, `attempts` and `not_before` |

**The document is only read.** The body of the job is the PDF that the *Microsoft Print To PDF*
driver wrote, and the server never changes it. A body that does not start with `%PDF` is refused
with `415`.

**The options travel next to the document,** in the `X-Options` header, because they are not
inside the PDF any more. The header is untrusted input: an option that is not known is an error
(`400`), not something to ignore. The server answers `X-Applied-Options` with the settings it
will really use, because the server is the supervisor and the real printer wins.

**The line.** One worker per profile, one job at a time, in the order of the numbers of the
jobs. The profiles do not wait for each other, so two printers print at the same time. A profile
that is added while the server is running gets its worker within five seconds.

**Nothing is lost.** A job that was being printed when the server stopped goes back to the queue
when the server starts again, and the waiting jobs are still there.

**A printer that is not there does not lose the job.** It goes back to the queue and waits
longer and longer, up to five minutes, and it is given up on after ten tries. The wait is kept
in the database, so it survives a restart.

**Proven by a real run with `curl` over HTTPS:** the job was accepted with
`{"job_id":1,"position":1}` and the header `X-Applied-Options`; three jobs to one profile came out
`done` in the order they came in, with three documents in the folder of the spool; a profile that
was added while the server was running got its worker; a printer that is not there left the job
`queued` with the number of tries going up; the server was killed and started again and the
waiting jobs were still there; a waiting job was cancelled; a job of another client was `403`; a
body that is not a PDF was `415`; an option that is not known was `400`.

14 integration tests in `crates/rusty-server/tests/api_s05.rs`.

**Still open: the run on a real Windows** with the *Microsoft Print to PDF*, where the backend
is SumatraPDF and not the fake one that writes the document into a folder.

### BL-005 — the core of the server: config, database, certificate and pairing

S04 is done in the code, and it is proven by a run on this machine. The server stands up,
it serves HTTPS with its own certificate, it gives a token for the right PIN, it refuses the
wrong one, and it locks an address out after five wrong PINs.

**What was built** (`crates/rusty-server/src/`):

| file | what it is |
|---|---|
| `config.rs` | the settings of the server, the folder of the data, the paths |
| `db.rs` | the database: the profiles, the clients, the jobs, the settings, the audit |
| `tls.rs` | the certificate of the server and the fingerprint of it |
| `auth.rs` | the hash of the PIN, the tokens, the book of the wrong PINs |
| `api.rs` | the routes of the API |
| `server.rs` | the bootstrap, the listener and the TLS |
| `main.rs` | the command line of the server |

The database is SQLite and it is built into the program, so there is nothing to install on
the machine of the server. It runs in the WAL mode, so a read does not stop a write.

The certificate is made by the server itself when it is not there yet, and it is kept
afterwards. The clients pin its fingerprint when they pair, so a new certificate would look
like another server. The fingerprint is the SHA-256 of the bytes of the certificate, and it
is written with a colon between every byte.

The PIN is hashed with Argon2id, and only the hash is kept. The token of a client is 32
random bytes, and only the SHA-256 of it is kept, so the database never holds a token that
could be used.

**The API that is there now:**

| route | what it does |
|---|---|
| `GET /api/v1/info` | it says that the server is there. It is open to everybody. |
| `POST /api/v1/pair` | it takes the PIN and gives a token. |
| `GET /api/v1/profiles` | it gives the profiles. The token has to be in the header. |

**The lockout.** Five wrong PINs from one address lock that address out for five minutes, and
the right PIN does not open it while it is locked. The book of the wrong PINs is in memory,
and it is gone when the server stops, so a restart gives every address a clean sheet.

**The proof.** The server was run for real, on this machine, and the answers came from
`curl` over HTTPS with the certificate of the server:

```
the server listens on 0.0.0.0:47631
the certificate: 4b023c1dba239f03c393e73d4821234776b98b687df0daf99518398bec2c8300
```

```
GET  /api/v1/info             200  {"server_id":"93636fe1…","pairing_enabled":true,…}
POST /api/v1/pair (wrong PIN) 401
POST /api/v1/pair (right PIN) 201  {"client_id":"…","token":"…"}
GET  /api/v1/profiles (token) 200  {"profiles":[{"id":"…","name":"Kasir",…}]}
GET  /api/v1/profiles (none)  401
```

The lockout was measured with six wrong PINs from one address:
`401 401 401 401 429 429`, and the right PIN while it was locked out was still 429.

**The command line of the server:**

```
rusty-server serve
rusty-server profile add --name "Kasir" --printer "EPSON L3210 Series"
rusty-server profile list
rusty-server profile remove <id>
rusty-server pin set 123456
rusty-server pin clear
rusty-server client list
rusty-server client revoke <id>
rusty-server info
```

**Seven faults of ours were found by the tests and are fixed:**

1. `SocketAddr::from` is not a constant function, so it could not be used for the address of
   the client in the tests.
2. Two tests that ran at the same time used the same folder of the database, and one of them
   took the PIN of the other away. Every test has a number of its own now.
3. The year in the test of the date was one year too early, and the test of the leap day was
   right. The date is right now, and it is checked against the answer of the system.
4. The fingerprint was written with two bytes in every group, and it came out with 79
   characters. It is one byte in every group now, and it comes out with 95.
5. The name of the machine was looked for in the text of the certificate, and it is in the
   bytes of it. The bytes are looked at now.
6. The subcommand of the command line was not left out, so `pin set 123456` was read as the
   command `pin 123456`.
7. The identity of the server was made when the server was built and not when the database
   was opened, so the `info` command said that the identity was not made yet.

**The tests:** 10 integration tests in `crates/rusty-server/tests/api_s04.rs` that run
everywhere, because they do not need the print system and they do not need a network. 19
suites are green.

### BL-004 — the print system was asked through the wrong door

The Windows run of the package **passed**: SumatraPDF left with the code 0, the PDF came out
whole with 603063 bytes and the header `%PDF-1.7`, and two copies of one page made two
pages. The print backend works.

But the list of the printers said `paper: (none reported) | duplex: no` for **every** printer
of the machine, and the machine has three EPSON printers that really have a duplex.

The report of `diagnose-printers.ps1` says what is really there, and it says two things that
were not known:

- `DeviceCapabilities` **works**. The printer `rusty-printer kasir` has ten papers, and the
  numbers are `1, 3, 5, 6, 7, 8, 9, 11, 12, 13`. The duplex is 0 for that printer, which is
  right, because it is the *Microsoft Print To PDF*.
- `Get-PrintConfiguration` **works too**, and it says `PaperSize = A4` and
  `DuplexingMode = OneSided`. But that is the **setting of the printer now**, and not what
  the printer can do. A printer that is set to one side can still print on both sides.
- The property of the configuration is called `DuplexingMode`, and not `Duplexing`. The old
  code asked for `Duplexing`, which is not there, so it always got nothing.

Three things were changed:

- The script is written to a file and run with `-File`, and not given with `-Command`. The
  script reads the abilities of the printers with a call of the print system, and that call
  is made from a type that `Add-Type` builds. The same script in a file is proven to work on
  the machine of the test, and the script that was given with `-Command` gave nothing for
  every printer.
- The abilities of the printer are now the **only** answer that counts for the papers and the
  duplex. The configuration of the printer is a fallback for when the print system does not
  answer, and WMI is not asked about the duplex at all, because WMI answered nothing for
  every printer too.
- The reason is written down when nobody answers. The list of the printers has now the field
  `abilities_error`, and the test prints it. A guess about why is not worth writing down.

The token `ignore-pdf-print-settings` is not sent. It is a token of SumatraPDF 3.7, and the
program that is used is 3.6.1.

### BL-004 — the papers are there now, and SumatraPDF is read closer

The Windows run of the package passed again, and the list of the printers is now full: every
one of the ten printers of the machine has its papers. `abilities_error` is `null` for all of
them, so the print system answered every time.

The papers of the real printers are:

- `EPSON L3210 Series`: A4, A6, A5, Letter, Legal, A3, A2
- `\\19.77.27.237\\EPSON L360 Series`: the same
- `rusty-printer kasir` and `rusty-printer struk` (the *Microsoft Print To PDF*): Letter,
  Tabloid, Legal, Statement, A3, A4, A5

The duplex is still `no` for every printer. That is not measured yet: the diagnostic only
looked at one printer, and that one is the *Microsoft Print To PDF*, which cannot print on
both sides. The diagnostic now measures **every** printer.

Three things were read out of the source of SumatraPDF 3.6.1, and they are in the code now:

- SumatraPDF reads `DC_PAPERS`, `DC_PAPERNAMES` and `DC_PAPERSIZE`, and it **gives up on a
  printer when the three counts are not the same**. It says nothing when it does, and nothing
  is printed. So the three counts are read here too, the printer has the field
  `counts_agree`, and the server **refuses the job with the reason** instead of losing it.
- The names of the papers are read with `DC_PAPERNAMES`, and those are the names the driver
  uses. SumatraPDF matches a paper name against those names exactly, so the names of the
  driver are the ones that are kept.
- `DC_PAPERSIZE` is 3, and not 17. The number 17 is `DC_ORIENTATION`.

The numbers of the capabilities were checked against `wingdi.h` of the mingw-w64 headers.

### BL-004 — S03 is done

The run passed, and everything that was open is now closed except one thing that cannot be
closed without paper and a pair of hands.

**The list of the printers works.** All ten printers of the machine are there, and every one
of them has its papers, taken from the names that the driver uses:

- `EPSON L3210 Series`: 28 papers, the first is `A4 210 x 297 mm`
- `\\19.77.27.237\\EPSON L360 Series`: 22 papers
- `\\19.77.27.40\\EPSON L3210 Series`: 28 papers
- `Microsoft Print to PDF`: 10 papers
- `Microsoft XPS Document Writer`: 107 papers
- `Fax`: 69 papers
- `OneNote (Desktop)`: 10, `OneNote for Windows 10`: 2
- `rusty-printer kasir`: 10, `rusty-printer struk`: 10

`abilities_error` is `null` for every one of them, and `counts_agree` is `true` for every one
of them, so SumatraPDF will not give up on any of them.

**The print works.** SumatraPDF left with the code 0, the PDF came out whole with 603063 bytes
and `%PDF-1.7`, and `pdfinfo` says it has two pages and that the page is A4 (595.32 x 841.92
points). Two copies of one page made two pages, so the copies are honoured. The producer of
the PDF is `Microsoft: Print To PDF`.

**The duplex is still not proven, and the software cannot prove it.** Every printer of the
machine answers 0 for the duplex, and the `Fax` answers -1. What that says is that the driver
of those printers reports one way of printing. Whether the printer can print on both sides on
its own is a fact about the printer, and not about the driver, and it is not known here. It
has to be answered by a real print and a real sheet.

So the server will never send a duplex that the driver does not report, and a job that asks
for a duplex on a printer that does not report one is printed on one side, with a note about
it. That is the safe thing to do, and it is what the supervisor already does.

### BL-004 — a check for the variables of the scripts

The run of the package failed before it did anything:

```
the test stopped with an error: Cannot bind argument to parameter 'Path' because it is null.
at: At C:\s03\run-s03.ps1:128 char:29
+     $stderrFile = Join-Path $outDir "rusty-cli-printers.err"
```

The variable `$outDir` was used on line 128 and was never given a value. The name of the
folder of the result in that script is `$ResultFolder`. It was a fault of ours, and it cost a
run of the human.

The parser of the scripts was not enough for that, because a script that parses can still use
a variable that was never given a value. So there is a second check now:
`tools/check-ps-variables.ps1`. It walks the tree of the script with the parser of
PowerShell, so it knows the order of the lines, and it says every variable that is used
before it is given a value.

It found nothing else in the scripts of the project, and it was tested against the fault
itself: a script with `$outDir` in it is caught, and the line is named.

The check is in the CI, next to the check that parses the scripts.

### BL-004 — the process died without a word

The Windows run of the new package failed at the very first step: the list of the printers
failed with an empty error, and the print failed with the same empty error. The report said:

```
error: the print failed: the list of the printers failed:
```

The error was empty and the exit code was not zero. That is the shape of a process that died,
and not of a script that failed. And the reason was in the buffer of the papers: the print
system writes the size of every paper as a `POINT`, and a `POINT` is two `LONG`, so every
paper takes **eight** bytes and not four. The buffer was four bytes per paper, so the print
system wrote eight bytes into it, overran it, and killed the process.

The size of the papers is now read with a buffer of eight bytes per paper, and the numbers are
read as two `Int32`.

Two things were done so that this cannot be silent again:

- When the script dies without a word, the exit code is written down in the error. An empty
  error is not left alone.
- The error of the program and its answer are kept apart in the test script. They were mixed
  with `2>&1`, and the error line came in the way of the JSON, so the JSON could not be read
  at all and the report said "Invalid JSON primitive: error".

**What the diagnostic proved meanwhile.** Every printer of the machine was measured, and the
counts of the papers, the names of the papers and the sizes of the papers are the same for
every one of them, so SumatraPDF will not give up on any of them:

| Printer | papers | counts agree | DC_DUPLEX |
|---|---|---|---|
| `EPSON L3210 Series` | 28 | yes | 0 |
| `\\19.77.27.237\\EPSON L360 Series` | 22 | yes | 0 |
| `\\19.77.27.40\\EPSON L3210 Series` | 28 | yes | 0 |
| `Microsoft Print to PDF` | 10 | yes | 0 |
| `Microsoft XPS Document Writer` | 107 | yes | 0 |
| `Fax` | 69 | yes | **-1** |
| `OneNote (Desktop)` | 10 | yes | 0 |
| `OneNote for Windows 10` | 2 | yes | 0 |
| `rusty-printer kasir` | 10 | yes | 0 |
| `rusty-printer struk` | 10 | yes | 0 |

The names of the papers of the EPSON are the names of the driver, and they are what SumatraPDF
matches exactly: `A4 210 x 297 mm`, `A6 105 x 148 mm`, `A5 148 x 210 mm`, `B5 182 x 257 mm`,
`Letter 8.5 x 11 in (216 x 279 mm)`, `Legal 8.5 x 14 in (216 x 356 mm)`, `A3 297 x 420 mm`,
`A2 420 x 594 mm`, `B4 257 x 364 mm`, `B3 364 x 515 mm`.

**The duplex of the EPSON printers is 0.** That is what the driver of those printers says,
and it is the same answer that SumatraPDF would get. Whether the printer can print on both
sides on its own is not answered by this: the driver reports one way of printing, and what
the printer can do with a sheet of paper is a fact about the printer, and not about the
driver. It has to be answered by a test on the printer itself, and that test needs paper and
a pair of hands.

The `Fax` printer answers -1 for the duplex, and -1 is the sign that the print system could
not answer at all.

### BL-004 — two wrong numbers, found in the source of SumatraPDF

The tokens of SumatraPDF were checked against the source of SumatraPDF 3.6.1 and against the
documentation of Windows, and not only against the documentation of SumatraPDF. Two things
were wrong.

**`DC_DUPLEX` was 6.** The number 6 is `DC_BINS`, the number of the paper trays. The lister
was asking every printer for its trays and reading the answer as its duplex. `DC_DUPLEX` is
7. The answer is now read the way SumatraPDF reads it, so the supervisor never says that a
printer cannot print on both sides while SumatraPDF is willing to do it.

**The paper was named, and the name can be ignored.** SumatraPDF matches the name of a
paper against the names that the driver of the printer uses, and takes it only when it is
exactly the name of the driver:

```cpp
// src/Print.cpp of SumatraPDF 3.6.1
for (int i = 0; i < n; i++) {
    char* paperName = printer->paperNames[i];
    if (str::EqIS(wantedName, paperName)) {
        return printer->papers[i];
    }
}
// not found: the paper of the printer wins
return devMode->dmPaperSize;
```

A driver that calls the A4 "A4 210 x 297 mm" makes `paper=A4` be ignored, and the paper of
the printer wins. The number of the paper in the `DMPAPER_*` list of Windows is the same on
every machine, so the server now sends `paperkind=9` as well. The number goes **after** the
name, because SumatraPDF reads the list from left to right and the last one wins.

The token `ignore-pdf-print-settings` is not sent. It belongs to SumatraPDF 3.7, and the
program that is used is 3.6.1, which does not know it. The source of 3.6.1 was searched for
it and for the reading of the preferences of the PDF, and neither is in it.

Two tests were broken and are fixed. The test of the lister used a shape of JSON that the
script does not write, so it had been failing since the shape of the script changed. The two
tests of the fake backend used the same folder, and the tests run at the same time, so they
took each other's folder away; the names of the folders and of the written files have the
name of the test in them now.

### BL-004 — the printers of the machine are asked, not guessed

The next Windows run of the package failed for two reasons, and they are apart from each
other.

**SumatraPDF was not there.** The package does not carry SumatraPDF, because it is GPLv3 and
this project is Apache-2.0. The run of before had the file next to the exe, and the fresh
copy of the package did not, so the print could not start. The test now fetches SumatraPDF
from the site of the author itself and checks the hash of the file before it uses it, so a
fresh copy of the package works without any step. The server also looks for SumatraPDF next
to its own program, and not only on the path of the system.

**Every printer had no papers and no duplex.** The machine has three EPSON printers that
really have a duplex, and the list said `paper: (none reported) | duplex: no` for all of
them. So the reading of the settings of the printers was not working, and it was not
working for a reason that was not known.

The reading was wrong in two places:

- `Win32_Printer.PaperSizes` is empty on most machines. The property that has the papers is
  `PaperSizeSupported`, and it is a list of the `DMPAPER_*` numbers.
- The DEVMODE says what the setting of the printer is **now**, and not what the printer can
  **do**. For the capabilities the call that answers the question is `DeviceCapabilities`:
  `DC_PAPERS` gives the papers the printer has, and `DC_DUPLEX` gives the number of the ways
  of printing, where more than one way means it can print on both sides.

The lister asks the printer itself now, with `DeviceCapabilities`, and asks every printer,
because the printers that did not answer the other ways gave nothing at all. The answer of
WMI is still used for the duplex and for the state of the printer, because WMI knows the
printer that is on a network and knows whether the printer is offline.

A script that only reads was added, `diagnose-printers.cmd`, that writes down what the
machine says about its printers from four places: `Get-Printer`, `Get-PrintConfiguration`,
`Win32_Printer` and the print system itself. It changes nothing. It is there so the next
run says what is really there, instead of guessing.

### BL-004 — the print backend works on Windows

The second Windows run of the package **printed**. The report of the run:

```text
the driver is there: Microsoft Print To PDF
Add-PrinterPort did not throw
the port is there: C:\rusty-s03\result\printed\printed.pdf
the printer 'rusty-s03-test' was made on the file port
a test document was made at C:\rusty-s03\result\test.pdf (615 bytes)
the print starts: two copies, one side, in colour, on A4
printed
printer:  rusty-s03-test
options:  2 copies, simplex, color, A4, portrait
detail:   SumatraPDF finished with exit code: 0, nothing was changed
the PDF that came out: 603063 bytes, first bytes: 25 50 44 46 2D 31 2E 37
the PDF has 2 pages. Two copies of one page would give two.
```

So the backend prints through SumatraPDF, the PDF comes out whole, and **two copies of one page
give two pages**. The run said FAILED, and that was **our own check that was wrong**: the check
compared the hex of the first bytes against the pattern `252D504446*`, but the hex that was
printed has spaces in it (`25 50 44 46 ...`), so the pattern never matched. The check is on the
text `%PDF` now.

The run also showed that **the papers and the duplex of the printers were all empty**, for
every printer of the machine, including two EPSON printers that really have a duplex. So the
reading of the DEVMODE was not working. It is fixed:

- `Get-PrintConfiguration` is asked with `-ErrorAction Stop`, because without it the cmdlet
  swallows its own error and the failure looks like an empty answer.
- `Win32_Printer` is asked as well. It knows the duplex and the papers of a printer on every
  Windows, and the papers are the numbers of `DMPAPER_*`, which are turned into the names that
  SumatraPDF wants.
- The state of a printer is only counted as offline when it really is: `WorkOffline`, or one of
  the states that mean the printer takes no job. A printer on a file port has no state at all,
  and it works.

The duplex can now be tried on a printer that really has it, with `-RealPrinter "<name>"`. It is
off by default, because it puts paper on a real printer.

### BL-004 — the first Windows run of the print backend failed to parse

The run gave nothing: `run-s03.ps1` had a parser error, so the whole script was refused
before a single line ran.

- `run-s03.ps1`: `$originalPort:` inside a string was a parse error in PowerShell. It is
  `${originalPort}` now.
- `repair-printing-components.ps1`: the same mistake with `$file:`. It is `${file}` now.
- The parser was the reason nothing was found, and it was never run on the build machine.
  PowerShell 7.4.6 is now installed here and `tools/check-ps-syntax.ps1` parses every
  script of `tools/`. It runs in CI, on Linux and on Windows.
- `run-s03.ps1` had three more faults that the parse error had hidden:
  - it used `Get-PrinterPort -Name`, which does not find a port whose name is a path. The
    ports are listed and the name is compared instead, the way the Plan C spike does it;
  - it moved the printer of Windows with `Set-Printer -PortName`. That way was never
    proven. The test now makes a printer of its own (`rusty-s03-test`) on the file port
    with `Add-Printer`, the way the spike does it, and removes it afterwards. The printer
    of Windows is never touched;
  - the test PDF had no table of offsets. SumatraPDF (MuPDF) is strict, so the offsets are
    written out now. The file was checked with `pdfinfo`: one page, A4, the text readable.
- The number of pages is an observation now, not the pass mark: the copies go into the
  DEVMODE of the printer, so it is the driver that decides whether they come out.
- The package is built again: `~/azalea-projects/s03-print.zip`. The first build of it
  did not replace the old zip, because the archive name already had the `.zip`.

## 2026-12-17 Hermes Agent
- [BL-004] **feat(server): the print backend, the printer list and the command line** (S03).
  - `crates/rusty-proto/src/options.rs`: the print options that travel next to the document.
    Every value is an enum, and the number of copies is checked.
  - `crates/rusty-server/src/backend/mod.rs`: the `PrintBackend` trait and the **supervisor**.
    The paper of the printer wins over the paper that was asked for, the duplex support of the
    printer wins over the duplex that was asked for, the copies are always honoured. Every
    change is returned, so it can be shown to the user and stored with the job.
  - `crates/rusty-server/src/backend/sumatra.rs`: the SumatraPDF backend, with a timeout that
    kills the process.
  - `crates/rusty-server/src/backend/fake.rs`: the fake backend for Linux and CI.
  - `crates/rusty-server/src/backend/powershell.rs`: the printers of the machine, read with
    PowerShell and JSON.
  - `crates/rusty-server/src/bin/rusty-cli.rs`: `printers --json` and `print`.
  - `tools/s03/**` and `third_party/README.md`: the manual test on Windows, and how to get
    SumatraPDF.
  - **The tokens of SumatraPDF were taken from its documentation, not guessed:** the copies are
    `3x` and not `copies=3`, and the duplex is `duplexlong` (long edge) or `duplexshort`.
  - The `fit` token is always sent, so a document is scaled onto the paper and never cropped.
  - Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -D
    warnings`, `cargo test --workspace` (18 suites green), the Windows GNU release build, and the
    command line was run on Linux: `printers`, `print` with every option, and the two paths of
    error.
  - **Not done: the Windows run.** The acceptance of S03 wants a PDF out of the printer. The
    package is `/home/ubuntu/azalea-projects/s03-print.zip`; `SumatraPDF.exe` (GPLv3, so it is
    not in the package) has to be put next to `rusty-cli.exe` first.

## 2026-12-17 Hermes Agent
- [BL-014] **WINDOWS 11 IS PROVEN** (run 7, `result_569`). `DESKTOP-3T8SQQ6`, Windows 11 Pro
  10.0.26300 build 26300, admin. The whole Plan C chain works on Windows 11 with no change at
  all: the file port was accepted, the printer was made on it, `Set-PrintConfiguration` wrote A4
  and it read back `paper='A4' color=True`, Word printed two documents in a row, both arrived
  intact (181833 bytes each, PDF 1.7, different md5), both were A4 (595 x 842 points), and the
  port was free at the end.
  - The driver list of Windows 11 is different (it has *Microsoft Virtual Print Class Driver*
    and *Microsoft PWG Raster Class Driver*), but the *Microsoft Print To PDF* driver behaves the
    same way.

## 2026-12-17 Hermes Agent
- [BL-014] **Q5 is answered, and run 5 was wrong** (run 6, `result_093`).
  - With `Set-PrintConfiguration` alone the printer was set to A4 and **Word printed A4**
    (`job-000005.pdf`, `job-000006.pdf`, MediaBox 595 x 842). The Letter of run 5 was **caused by
    our own broken DEVMODE write**, which left the printer with no settings, so it fell back to
    the default of the driver.
  - **The paper follows the printer**, not the application. The DEVMODE lock of BLUEPRINT §5.5
    does work, as long as the write lands.
  - **The native DEVMODE helper is removed.** `tools/spike-c/devmode.ps1` is deleted. Its
    read-back gave `paper='number 29283'`, which decodes to `/08/printing/devmodemap">` and some
    XML: that is the path of the registry of the driver, not a DEVMODE. The buffer was never
    filled. Three runs in a row it "succeeded" while writing nothing.
  - **The write has to be checked.** A write that leaves the printer with an empty DEVMODE is
    worse than no write: the printer prints on the wrong paper without a word.
  - The paper of the document in Word is a property of the **document** (`PageSetup`), not of the
    application (`Options` has no `PaperSize`).
  - Two fixes in the print script: the size of the port file started at -1, so the report said
    "settled at 0 bytes"; and the loop gave up when the watcher had already taken the file.

## 2026-12-17 Hermes Agent
- [BL-014] **M1 is proven a second time, through Word** (run 5, `result_123`), which is the path
  the product has to support. The job numbering fix works: the older documents were not
  overwritten.
  - **Q5 has a real problem, and this is the most useful finding of the spike.** The MediaBox of
    the two Word documents is 612 x 792 points, that is **Letter**, while the printer was set to
    A4. The documents of the Out-Printer method were 595.32 x 841.92, that is **A4**. So the
    paper of the PDF follows the **application**, not the printer.
    - This is the proof that BLUEPRINT §5.5 is right: the options of the client are a wish, the
      settings of the server are the truth. The server has to decide the paper.
    - The spike now sets the paper of Word to the same paper as the printer, and it measures the
      page size of every document from the MediaBox, so the answer is a number.
  - **The DEVMODE read-back is all zeroes.** The write was accepted, but the DEVMODE that comes
    back is empty. That is worse than no write, because an empty DEVMODE can wipe the settings
    the driver had. `Set-PrintConfiguration` is the primary way now, because it worked on this
    machine and it has a read-back of its own. `DocumentProperties` is the fallback, and it now
    refuses a write that leaves zeroes behind.

## 2026-12-17 Hermes Agent
- [BL-014] **M1 is proven** (run 4, `result_647`). Two prints in a row, both documents arrived
  intact (51056 bytes each, PDF 1.7, different md5), and the port was free again.
  - The **exclusive open works on Windows**: the report saw the port file as LOCKED while the
    spooler was writing it. The authoritative signal of BLUEPRINT §5.5 is real.
  - **A bug of our own, found by the run:** the job number started at 1 on every start of the
    watcher, and a rename on Windows overwrites the file that is already there. So the document of
    run 2 was destroyed by run 4. `spool::next_job_id` continues where the folder was left, and
    `take` never overwrites a name that is taken. Two tests keep that true.
  - **DEVMODE:** the size query of `DocumentProperties` has to use the mode 0, not `DM_OUT_BUFFER`
    with no buffer. That is why every field read back as zero.
  - **`[short]` is not a type of PowerShell**, it is `[int16]`.
  - **Word `PrintOut` takes every argument by reference**, and PowerShell cannot pass a bool to
    them. `PrintOut()` with no argument at all is used now.

## 2026-12-17 Hermes Agent
- [BL-014] fix(spike): three more script bugs, found by run 3 (`result_500`).
  - **`ShellExecute` has no 6 argument overload in the COM binder of PowerShell**, so the print
    threw every time and nothing arrived. The print now goes through `Word.Application` first
    (a real document, printed to a named printer without a dialog), then `Out-Printer` with text
    (the driver turns it into a PDF, and it always works), and only then the `printto` verb.
  - **`OpenPrinter` needs the handle as an out parameter.** Without it the call fails with the
    error 87, which is why the DEVMODE was never written. `tools/spike-c/devmode.ps1` is fixed.
  - **`Set-PrintConfiguration -Color` is a boolean on the PowerShell 5.1 of Windows 10**, not a
    name like GrayScale. Both forms are tried now.
  - **Q7 is answered:** two printers on one client, each on its own file port, both created.
  - **And a correction:** the 5818 byte document of run 2 was **not** the test file (414 bytes,
    PDF 1.4). It was PDF 1.7, so the browser had rendered it. The transport was proven **through
    the browser**, not through the driver alone.

## 2026-12-17 Hermes Agent
- [BL-014] **the Plan C transport is proven on a real Windows 10** (run 2, `result_323`).
  - The printer was created on the file port, a document arrived (5818 bytes, PDF 1.7), the watcher
    took it as `job-000001.pdf` and the port was free again. The whole premise of Plan C holds.
  - What was still broken, and is now fixed:
    - the output of the print script was lost, because it said everything through `Write-Host`.
      It uses `Write-Output` now, the same bug as the install script had.
    - the DEVMODE could not be written. `Set-PrintConfiguration` failed on the `Collator`
      property and `PrinterSettings` said the printer was not valid. New `devmode.ps1` writes the
      DEVMODE through the `DocumentProperties` call of `winspool.drv`, which works on every
      Windows whatever the version of PowerShell is, and it changes only the settings that are
      asked for.
    - only one document arrived out of two prints. The watcher needs about a second to take a
      document, and the second print overwrote the port before that. The run script now waits
      six seconds between the prints.
  - **New mode: `run-spike-c.cmd manual`.** The script does not print anything itself, it only
    watches, and **the human prints from Word or from the browser**. That is the path the
    product has to support, so it is the one that matters.
  - The test document gets a fresh name every time, so the second print cannot be the first
    file again, and the jobs in the spooler are reported before and after every print.

## 2026-12-17 Hermes Agent
- [BL-014] fix(spike): three script bugs found by the first Windows run.
  - **The human ran the package on Windows 10** (`result_195`). The report was there this time,
    and it says: **the file port was created.** `C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf`
    is in the list of the ports of the machine. The Plan C premise held.
  - But the script did not see it, so the printer was never made and nothing was printed. Two
    bugs:
    - `Get-PrinterPort -Name` does not find a port whose name is a path with backslashes. The
      lookup is now done by listing the ports and comparing the names.
    - the install script said everything through `Write-Host`, which does not go into the
      pipeline, so the caller captured nothing. It now uses `Write-Output`.
  - The watcher writes its log where it is told to (`--log <file>`), so the log lands in the
    result folder and survives a crash of the run script.
  - The print goes through `ShellExecute` with the verb `printto`, which is how Windows prints
    a file to a chosen printer and hands the file to the driver as a document. `Out-Printer`
    only sends text, so the driver never got a document.
  - A watchdog job makes sure the run always ends, even if the driver waits on a dialog.

## 2026-12-16 Hermes Agent
- [BL-014] fix(spike): the report is written as the run goes on, so a crash still leaves one.
  - The human ran the package and the **result folder was empty**. The cause: `report.txt` was
    written on the last line only, so any failure before that left nothing behind. Now every line
    is appended to the report as it is said, and the same for the per profile print log.
  - Every child script call is wrapped in try/catch, so one failure does not kill the run, and the
    exception, its type and the place are written down.
  - `install-fileport-printer.ps1` tries **three forms of a file port** and reports which one
    Windows accepted: A = the full path of the file, B = the folder, C = `PORTPROMPT:`. Before
    this there was only one try, and a refusal killed the whole run.
  - The settings of the printer are set with `Set-PrintConfiguration` when the machine has it, and
    with `System.Drawing.Printing.PrinterSettings` otherwise, and the assembly is loaded with
    `Add-Type` first. Before this the script used `System.Drawing` without loading it.
  - `print-test-document.ps1` printed a **text** job (`Get-Content | Out-Printer`), so the driver
    never got a document. It now prints through the Windows printing API, and it looks for the
    document in the port **and** in the job file, because the watcher takes it out within a second
    and the script used to miss it.
  - New `run-spike-c.cmd`: does not depend on the execution policy, and checks that the shell is an
    administrator one before it starts.

## 2026-12-16 Hermes Agent
- [BL-014] **S02b: the Plan C spike is built and packaged.**
  - `crates/rusty-client/src/spool.rs` — the watcher, the product logic of the Plan C intake. It
    decides a file is complete with two signals: the writer let go of the handle (a sharing
    violation on the exclusive open, Windows only) and the size stopped changing. The document is
    **moved**, never copied, so it can never be read half-written.
  - `crates/rusty-client/src/bin/spike_c.rs` — the spike binary. It watches the ports, takes every
    finished document, and writes a log with the size and the first bytes of each one.
  - `tools/spike-c/` — `install-fileport-printer.ps1` (file port + driver + locked DEVMODE),
    `print-test-document.ps1` (prints and watches the port, reports the lock and the magic),
    `cleanup-printers.ps1`, `run-spike-c.ps1` (the whole run, gathers the result folder),
    `README-WINDOWS.md`.
  - `docs/SPIKE-C-RESULTS.md` — the seven questions, all `WAITING FOR THE HUMAN`.
  - **Verified on Linux:** three documents in a row arrive intact and separated, and two profiles
    work at the same time, each with its own folder and its own document. 5 unit tests.
  - The Windows package is `~/azalea-projects/s02b-spike.zip` (spike_c.exe + 4 scripts).

## 2026-12-16 Hermes Agent
- [BL-014] docs: one client printer per profile, each with its own folder and its own file port.
  - The human asked whether the profiles can be separate printers on the client. **They already are
    the design** (BLUEPRINT §2), and Plan C keeps it with one adjustment: the file port is per
    profile (`<spool>\<profile_id>\out.pdf`), so two profiles never share a file and the watcher
    always knows the profile of a document.
  - Two jobs for **different** profiles can never collide; two jobs for the **same** profile still
    do, and §5.5 serialises them.
  - New must-fix item **M10**. New test matrix row 14.

## 2026-12-16 Hermes Agent
- [BL-014] **D-007 is ACTIVE: the client intake path is Plan C.** The human signed it off
  ("kakak putuskan untuk tinggalkan IPP, dan beralih ke Plan C yang lebih futureproof").
  - **BLUEPRINT.md rewritten:** §1 (why), §3.1 (diagram), §3.2 (`rusty-ipp` parked), §3.3 (job
    flow), §4 (the intake and the options rows of the table), §5.1 (`X-Options` and
    `X-Applied-Options`, the server as the supervisor), §5.4 (the backend supervises, the format is
    always PDF), §5.5 (the file drop and the safe pickup), §5.6 (the file port and the locked
    DEVMODE), §5.7 (Plan A/B/C, Plan C chosen), D3 (port 47633 is the client control API now),
    S01 (parked), S02 (closed, the Plan A path did not survive) and **S02b** (the new gate).
  - **BLUEPRINT §5.7** now records why Plan A and Plan B were dropped, with the six runs as proof.
  - `docs/DECISIONS.md` D-007 → ACTIVE, `handoff/DECISIONS.md` D-004 → ACTIVE.
  - `handoff/BACKLOG.md` BL-003 → DONE (closed), BL-014 → READY.
  - `docs/PROGRESS.md`: S02 → `[x]`, S02b added as the gate.
  - The server is unchanged: pairing, TLS, DB, queue, SumatraPDF backend, discovery, control API,
    tray and admin UI all stay.

## 2026-12-16 Hermes Agent
- [BL-014] docs: the print options travel apart from the PDF and the server is the supervisor.
  - The human proposed that the options travel apart from the PDF and are assembled into the print
    command on the server. That is already the shape of BLUEPRINT §5.1 (`X-Options`) and §5.4 (the
    SumatraPDF mapping), so nothing had to be redesigned.
  - What the discussion added: the **precedence** (the server printer wins over the client request),
    the **feedback** (`X-Applied-Options` carries the settings the server really used) and the
    **DEVMODE lock** (the client service fixes the default of the printer it installed).
  - New must-fix items: **M7** (the server reports what it really used), **M8** (the client locks the
    DEVMODE), **M9** (`X-Options` is validated strictly, BLUEPRINT §0.11).
  - Recorded that paper size, orientation and colour are baked into the client PDF, that the server
    recovers them by overriding rather than by reading them back, and that "scale to fit" is the one
    choice the user cannot make any more.

## 2026-12-16 Hermes Agent
- [BL-014] docs: record Plan C as the leading candidate, with the answers and the must-fix list.
  - `docs/DECISIONS.md` D-007 (new, status **PROPOSED**): why the IPP Class Driver needs the IPP
    port monitor, why Plan C is the leading candidate, the answers to the three questions of the
    human (custom printer in Devices and Printers, the file overwrite race, the lost per-job
    duplex), and the must-fix list **M1–M6**.
  - `handoff/DECISIONS.md` D-004 (new, PROPOSED): the short agent-facing version.
  - `handoff/BACKLOG.md` BL-014 (new, PROPOSED): the Plan C spike as an S02b item. It waits for the
    human to sign off D-007; if Plan A is kept, the item is dropped.
  - `BLUEPRINT.md` §5.7: a pointer to D-007 was added. **The specification itself is unchanged**
    until the human signs off — the decision is still open.
  - `handoff/BACKLOG.md` BL-003: the six Windows runs and what each of them proved are written
    down, so the next agent does not repeat them.
  - The duplex answer: a duplex checkbox in the client tray, read by the client service and sent in
    the `X-Options` header. BLUEPRINT §5.1 and §5.4 already carry `sides` and the SumatraPDF
    `duplex` mapping, so **the server needs no change**.
  - Verification: no code changed, so `cargo fmt --check`, `cargo clippy -- -D warnings` and
    `cargo test --workspace` are untouched and stay green.

## 2026-12-16 Hermes Agent
- [BL-002] feat(ipp): the minimal IPP codec (S01) is done.
  - Added `crates/rusty-ipp/src/`: `tag.rs` (group and value tags of RFC 8010 §3.5),
    `value.rs` (all 21 value syntaxes plus `DateTime`, `Resolution`, `RangeOfInteger`,
    `LocalizedText`, `Member`), `message.rs` (`IppMessage`, `Request`, `Response`,
    `AttributeGroup`, `Attribute`), `encode.rs`, `parse.rs`, `response.rs` (`ok_response`,
    `error_response`), `error.rs`, `limits.rs`.
  - The public API follows BLUEPRINT S01: `parse(bytes) -> Result<(IppMessage, &[u8])>`,
    `encode(&IppMessage) -> Vec<u8>`, plus `parse_request`/`parse_response` for the callers
    that know their own role, and the response helpers.
  - The codec is pure: it does no I/O and pulls in no networking or async dependency.
  - Hard limits in `limits.rs`: 64 groups, 1024 attributes per group, 256 values per
    attribute, 256-octet names, 1 MiB values, collection depth 8, 256 members per collection.
  - Tests: 6 golden (5 fixture files under `tests/golden/`), 5 proptest, 4 regression,
    17 robustness, 1 doctest = 33 green. `cargo check --workspace --target
    x86_64-pc-windows-msvc` is green too.
  - Two defects were found by the property tests and are now pinned by `tests/regression.rs`:
    the encoder wrote the member name once per value, and the parser merged a member only
    with the member right before it. RFC 8011 §5.3.2 says a member name appears once in a
    collection and RFC 8010 §3.1.5 says the further values are additional values.
  - `proptest` is the only new dependency (dev-dependency of `rusty-ipp`); the reason is in
    `docs/PROGRESS.md` under "Deviations".
  - The proptest seed file `tests/property.proptest-regressions` is committed, so the case
    that found the collection defect keeps running.

## 2026-12-16 Hermes Agent
- [BL-003] fix(spike): the install scripts never ran, because the arguments were passed wrong.
  The second run on Windows showed the same five lines for all five methods and none of the
  output of the install scripts. The cause was the array splat:
  - `& $scriptPath @args` with `$args = @("-Port", $Port)` does not bind `-Port` to the
    parameter `Port`; PowerShell tries to read the text `"-Port"` as an `Int32` and fails, so
    the script never ran and its error was all that was left. The fix is a hashtable splat,
    `$params = @{ Port = $Port }`, which binds by name.
  - The printer of an earlier run was found by the check of every method, so the loop stopped
    at the wrong one. The printers of the earlier runs are now removed before the loop, and the
    port of the candidate is read through CIM, because PowerShell 5.1 leaves `PortMonitor` empty.
  - `install-method5-ipp-port.ps1` checks that the port really exists after it was made, and
    tries `Add-Printer -IppURL` as a fourth way.
  - The spike answers `Get-Printer-Attributes` with `printer-uri-supported`,
    `ipp-versions-supported`, `charset-configured`, `charset-supported`, `media-supported`,
    `media-default`, `print-quality-supported`, `print-quality-default`,
    `orientation-requested-supported` and `sides-supported`.

## 2026-12-16 Hermes Agent
- [BL-003] fix(spike): the printer was created on a RAW port, so nothing reached the listener.
  The first run on a real Windows 10 (build 19045, PowerShell 5.1) proved that:
  - `Add-Printer -ConnectionName` only takes a UNC share name, never a url, so it always fails.
  - `Add-PrinterPort` has no IPP parameter. With `-PrinterHostAddress` it creates a Standard
    TCP/IP port in **RAW** mode: the spooler writes raw bytes while the listener speaks HTTP,
    so the job never arrives. The printer looks perfect in `Get-Printer` and is still useless.
  - `Add-Printer -IppURL` is the right cmdlet, but it is not in the parameter set of the
    PowerShell 5.1 of this Windows 10 build.
  - The winner is the **Internet Port** (the monitor `ippmon.dll`), made through CIM with the
    full url as the port name. New script `tools/spike/install-method5-ipp-port.ps1`.
  - `run-spike.ps1` now checks the port monitor of the printer's port instead of only checking
    that the printer exists, and it tries method 5 first.
  - The spike answers `Get-Printer-Attributes` with the `printer-uri` of the request, sends
    `uri-security-supported`, and accepts the formats the Windows drivers produce
    (`application/urf`, `application/pcl`, `application/postscript`) and not only
    `application/pdf`.
  - The integration test gave every test run its own spool directory; the tests were sharing
    one and the saved jobs of one test showed up in the assertion of another.

## 2026-12-16 Hermes Agent
- [BL-003] feat(spike): one command for the human, and the result comes back as a zip.
  - `tools/spike/run-spike.cmd`: double click it, it asks for the administrator rights itself.
  - `tools/spike/run-spike.ps1`: does the whole spike in one go — checks the machine, starts the
    listener, tries the four install methods until one works, prints a test page through the
    Windows spooler, sends a test job over IPP, stops the listener and collects everything into
    `result/` and `result.zip`.
  - The PowerShell scripts were tested with pwsh 7.4.6 on Linux, which found four real defects
    that would have broken the run on Windows:
    1. `install-method4-hostnames.ps1` used `$host` as the loop variable. `$Host` is a read-only
       automatic variable in PowerShell, so the script died. It now uses `$hostName`.
    2. `run-spike.ps1` used `Start-Process -WindowStyle Hidden`, which is not supported on every
       PowerShell edition. The parameter is gone.
    3. `run-spike.ps1` never wrote `report.txt`; only the other three files were in the zip. The
       report is now written before the zip is made.
    4. `send-test-job.ps1` built the IPP request with `AddRange` on an `Object[]`, which failed
       at runtime, and it printed the status code with a format string that was never applied. Both
       are fixed; the request now reaches the listener, the document lands in the spool and the
       status code reads 0x0000.
  - The listener check no longer uses `Get-NetTCPConnection`; it opens a TCP connection itself.
  - `tools/spike/README-WINDOWS.md` was rewritten for the one-command flow.

## 2026-12-16 Hermes Agent
- [BL-003] build: the spike is shipped as a Windows package, so the human needs no Rust.
  - Built `spike.exe` for `x86_64-pc-windows-gnu` (release, 1.05 MB, statically linked with mingw)
    and packed it with the seven PowerShell scripts and `tools/spike/README-WINDOWS.md` into
    `/home/ubuntu/azalea-projects/s02-spike.zip`.
  - `tools/spike/README-WINDOWS.md`: the step-by-step for Windows, in Indonesian: what to run,
    what to send back and how to clean up.
  - Fixed `check-prerequisites.ps1`: the port check told the human to stop the spike, which is
    the opposite of what is needed. It now recognises the spike process and says so.

## 2026-12-16 Hermes Agent
- [BL-003] feat(client): the S02 loopback IPP spike, its scripts and its results sheet.
  - `crates/rusty-client/src/bin/spike.rs`: a loopback IPP listener on `127.0.0.1:47633` that
    answers `Get-Printer-Attributes` (0x000b), `Validate-Job` (0x0004) and `Print-Job` (0x0002),
    saves the document into `spool/job-<n>.bin` and logs every request in full: the HTTP headers,
    the operation, every attribute, the `document-format` and a hex dump of the head of the
    document. The advertised formats can be changed with `--formats`, so the effect of
    `document-format-supported` on what Windows sends can be measured.
  - `crates/rusty-client/tests/spike.rs`: 8 integration tests that drive the listener as a process
    over the loopback interface. They prove the job arrives byte for byte, the answer is
    `successful-ok` with a `job-id`, a job without a format uses the default format, a format that
    is not advertised is refused with 0x0408 and is not saved, and a body that is not IPP is
    refused with HTTP 400.
  - `tools/spike/`: six PowerShell scripts — `check-prerequisites.ps1`, the four install methods of
    BLUEPRINT §5.6 (`install-method1-add-printer.ps1`, `install-method2-add-printerport.ps1`,
    `install-method3-printui.ps1`, `install-method4-hostnames.ps1`), `send-test-job.ps1` (proves
    the listener without Windows) and `cleanup-printers.ps1`.
  - `docs/SPIKE-RESULTS.md`: the six questions of BLUEPRINT S02, laid out and waiting for the
    answers. No Windows result was invented.
  - Dependencies added to `rusty-client`: `axum` 0.8.9 and `tokio` 1.53.4, per BLUEPRINT §4.
  - Verification: `cargo build --workspace`, `cargo fmt --all -- --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (41 tests) and
    `cargo check --workspace --target x86_64-pc-windows-msvc` — all green.
  - Notes: the step stays open. The Windows runs are still to be done by the human, and BL-004
    does not start before that.

## 2026-12-16 Hermes Agent
- [BL-003] fix(spike): the printer is installed on Windows now; the check of the port in the
  runner was wrong, so no print was ever attempted.
  - **Run 5 installed the printer.** Method 2 worked: the port was created, the check of the
    port passed (address 127.0.0.1, number 47633, protocol RAW) and the printer was made on it
    with the *Microsoft IPP Class Driver*.
  - **The runner skipped every method anyway.** It wrote number: none and address: none, then
    "that port does not reach the listener, so this method is skipped", then
    "PRINTER NOT INSTALLED" and "print page: skipped, no printer". The reason:
    **Get-PrinterPort leaves PortNumber, Protocol and PrinterHostAddress empty in PowerShell
    5.1**, whichever way it is called. The details are in the registry:
    HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\<name> has HostAddress, Port,
    Protocol and PortMonitor. The empty table was visible in ports.txt of the result.
  - tools/spike/run-spike.ps1: the details of the port come from the registry, with CIM as
    the second place; the printer whose port really points at 127.0.0.1:<port> wins; the
    address has to be the loopback address, because the machine has several ports of the
    project on other addresses; ports.txt gets the same details; the number of Print-Job in
    the log of the listener is counted, because that is the proof that the spooler sent
    something.
  - tools/spike/install-method2-add-printerport.ps1: a port that already points at
    127.0.0.1:<port> is reused instead of getting a new name every run, so the ports do not
    pile up. The check of the port reads the registry as well.
  - tools/spike/install-method5-ipp-port.ps1: the name of the feature is
    Printing-Foundation-InternetPrinting-Client.
  - **The Internet Port is out on this machine.** ippmon.dll is missing although the feature
    is reported as Enabled, Add-Printer -IppURL says "The specified WSD or IPP print device
    was not found", the Internet Port through CIM says "The requested operation is not
    supported" and printui.dll opens the dialog with 0x00000704.
  - The proof is still missing: the log holds two Get-Printer-Attributes of wPrintWindowsDoc
    and one Print-Job of send-test-job.ps1, but **no** Internet Print Provider request and no
    Print-Job from the spooler.
  - Verification: cargo build --workspace, cargo fmt --all -- --check,
    cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (12
    suites green) and the build of the Windows binary.
  - The step stays open. The new package is ~/azalea-projects/s02-spike.zip.

## 2026-12-16 Hermes Agent
- [BL-003] fix(spike): the answer of the spike is accepted by Windows now; the printer install
  was still broken and the dialog with 0x00000704 is gone.
  - **Run 4 proved the fix of run 3.** The log holds five requests from Windows itself and
    **none of them was retried** (run 3 had four retries of the same request). Two Windows
    components talk to the listener: `wPrintWindowsDoc` with the uri `ipp://.../ipp/print`
    and `Internet Print Provider` with the uri `/p/1`. The answer of the spike is well formed
    and Windows takes it.
  - `wPrintWindowsDoc` asks for **18 attributes** by name. All of them are in the answer now:
    `printer-uuid`, `printer-info`, `printer-location`, `document-format-preferred`,
    `document-format-default`, `printer-make-and-model`, `mopria-certified`,
    `mopria_certified`, `printer-firmware-name`, `printer-firmware-string-version`,
    `media-type-supported` and `printer-device-id` were missing.
  - **The dialog with the error 0x00000704** is `ERROR_UNKNOWN_PORT` ("the specified port is
    unknown") and it came from `printui.dll` (method 3): the *Internet Printing Client*
    feature is reported as enabled but `ippmon.dll` is not on the machine, so `printui.dll`
    opens a **modal dialog** and the run waits for it. The check for `ippmon.dll` now comes
    first, so the method is skipped instead.
  - **The printer was still not installed.** `Remove-PrinterPort` did not remove the port of
    the earlier run, so `Add-PrinterPort` said "The specified port already exists" and the
    printer was made on the port that was there. The port is now removed from the registry as
    well, a new name is used when it is still there, and the port is **verified to exist**
    before the printer is made, because a printer on a port that does not exist is exactly
    the error `0x00000704`.
  - **The check of the port was wrong.** `Get-PrinterPort -Name` returns an object whose
    `PortNumber` and `Protocol` are empty in PowerShell 5.1, so every method was skipped and
    no print was ever attempted. The ports are read by enumeration now.
  - The hex dump of a request is 2048 bytes, so the whole request of Windows (577 bytes) is
    in the log.
  - Verification: `cargo build --workspace`, `cargo fmt --all -- --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (12
    suites green). The request of Windows was rebuilt byte for byte with the 18 attributes;
    the answer holds every one of them, version 2.0, status `0x0000`.
  - The step stays open: the print job from the Windows spooler has not arrived yet. The new
    package is `~/azalea-projects/s02-spike.zip`.

## 2026-12-16 Hermes Agent
- [BL-003] fix(spike): the codec speaks IPP 2.0, the answer is well formed, and the TCP port with
  the IPP class driver is the winner.
  - **Run 3 overturned the conclusion of run 1.** The log of the run holds a request from
    Windows itself: `user-agent: Internet Print Provider`, `operation: 0x000b`
    (`Get-Printer-Attributes`), 117 bytes, over the Standard TCP/IP port. So a plain TCP port
    with the *Microsoft IPP Class Driver* carries IPP; the Internet Port and the *Internet
    Printing Client* feature are **not** needed. The RAW port was never the problem.
  - `crates/rusty-ipp/src/parse.rs`: `is_supported_version` accepts 1.0, 1.1 and 2.0. Windows
    sends 2.0 first; the wire format is the same as 1.1, so it is a version check only.
  - `crates/rusty-ipp/src/response.rs`: `ok_response_with_version` and
    `error_response_with_version`. The answer has to carry the version of the request.
  - `crates/rusty-client/src/bin/spike.rs`: `printer-state-reasons` is an enum now, not a
    keyword (RFC 8011 §5.4). `Print-Job` and `Validate-Job` answer with a Job group
    (`job-uri`, `job-id`, `job-state`, `job-state-reasons`, `job-printer-uri`). Added
    `printer-type`, `color-supported`, `copies-*`, `number-up-*`, `printer-resolution-*` and
    `job-attributes-supported`. The raw bytes of every request and of every answer go into
    the log, so the next run can be read instead of guessed.
  - `tools/spike/run-spike.ps1`: method 2 is tried first; a port reaches the listener when it
    is an Internet Port **or** a TCP port on the right number with an IPP driver; the printer
    on the right port wins; the state of the print job is read from the spooler
    (`Get-PrintJob`).
  - `tools/spike/install-method2-add-printerport.ps1`: the printers of the earlier runs go
    first, because a port cannot be removed while a printer still uses it. That was the
    "The specified port already exists" of run 3.
  - `tools/spike/check-prerequisites.ps1`: the feature name of the Internet Printing Client is
    `Printing-Foundation-InternetPrinting-Client`, not `Printing-InternetPrintingClient-Features`.
  - `docs/SPIKE-RESULTS.md`: run 3 written, the wrong conclusion of run 1 marked as wrong,
    the tables of the questions 1, 2 and 4 filled in.
  - `BLUEPRINT.md`: §5.6 corrected (the winner is method 2, no feature needed), §5.5 gained
    the two rules of the codec (speak 2.0, answer in the version of the request) and the note
    about the value syntax of the state reasons.
  - Verification: `cargo build --workspace`, `cargo fmt --all -- --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (12
    suites green). The request of Windows was rebuilt byte for byte (117 bytes, version 2.0)
    and answered by the new spike: version 2.0, status `0x0000`, request-id 11.
  - The step stays open: whether Windows accepts the answer on the machine is not proven yet.
    The new package is `~/azalea-projects/s02-spike.zip`.

## 2026-12-16 Hermes Agent
- [BL-001] docs: recorded the human's answers to the BLUEPRINT open decisions.
  - D1 Rust (ACTIVE), D2 Apache-2.0 (ACTIVE) + full `LICENSE` text, D3 ports 47631/47632/47633
    (ACTIVE), D4 the server is a tray app with autostart in v1 (ACTIVE).
  - Updated `docs/DECISIONS.md`, `docs/PROGRESS.md` (Open issues → none), `AGENTS.md`,
    `handoff/HANDOFF.md`.
  - The repo stays local; the human did not ask for a GitHub push.

## 2026-12-16 Hermes Agent
- [BL-001] chore: project made handoff-ready and the S00 scaffold written.
  - Created the workspace: root `Cargo.toml` (members `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`), `rust-toolchain.toml`, `.gitignore`, `.github/workflows/ci.yml`.
  - Created four crates with stub sources (`rusty-proto` holds the default port constants; `rusty-ipp`/`rusty-server`/`rusty-client` are placeholders).
  - Created `docs/PROGRESS.md` (S00–S12 checklist, Deviations, Open issues), `docs/DECISIONS.md`, `README.md`, and the handoff set (`SCOPE.md`, `BACKLOG.md`, `DECISIONS.md`, `HANDOFF.md`, `CHANGELOG.md`).
  - Copied `BLUEPRINT.md` verbatim as the technical specification.
  - Verification: `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` — all green.
  - Notes: no code from the abandoned `rustility-printer` was copied (see handoff/DECISIONS.md D-002). BLUEPRINT open decisions D1–D4 are still unconfirmed by the human.
