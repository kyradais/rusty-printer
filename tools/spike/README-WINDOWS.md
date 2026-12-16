# S02 SPIKE — langkah demi langkah di Windows

Paket ini berisi apa yang Kakak perlukan untuk menjalankan spike loopback IPP.
**Kakak tidak perlu install Rust.** `spike.exe` sudah di-build untuk Windows.

## Isi paket

```
spike.exe                                  listener IPP (s02-spike folder)
check-prerequisites.ps1                    cek dulu: fitur Windows, driver IPP, port
install-method1-add-printer.ps1            metode 1: Add-Printer -ConnectionName
install-method2-add-printerport.ps1        metode 2: Add-PrinterPort + Add-Printer
install-method3-printui.ps1                metode 3: rundll32 printui.dll
install-method4-hostnames.ps1              metode 4: localhost vs 127.0.0.1 vs nama mesin
send-test-job.ps1                          kirim job tanpa Windows (cek listener)
cleanup-printers.ps1                       hapus printer/port yang dibuat spike
```

## Yang perlu ada di komputer

- Windows 10 atau Windows 11
- PowerShell (bawaan Windows)
- **Internet Printing Client** — fitur Windows opsional. Cek di
  `Settings > Apps > Optional features`. Kalau belum ada, aktifkan lewat:
  ```powershell
  Disable-WindowsOptionalFeature -Online -FeatureName Printing-Foundation-Features -NoRestart
  Enable-WindowsOptionalFeature -Online -FeatureName Printing-InternetPrintingClient-Features -All -NoRestart
  ```
  (Kalau `Enable` bilang "feature not found", namanya berbeda di build Kakak —
  `check-prerequisites.ps1` akan printing nama fitur yang tersedia.)
- PowerShell harus **elevated** (klik kanan → Run as administrator) untuk step install printer.

## Langkah 1 — jalankan listener

Buka PowerShell **biasanya** (tidak perlu admin) di folder paket:

```powershell
cd <folder paket>\s02-spike
.\spike.exe --port 47633 --spool .\spool --log .\spike.log
```

Outputnya harus seperti ini — kalau tidak, port-nya dipakai program lain:

```
rusty-printer S02 spike
listening on 127.0.0.1:47633
spool directory: C:\...\s02-spike\spool
log file:        C:\...\s02-spike\spike.log
advertised formats: application/pdf
```

**Biarkan jendela ini terbuka.** Listener harus hidup selama Kakak print.

## Langkah 2 — cek komputer dulu

PowerShell **elevated**, di folder paket:

```powershell
cd <folder paket>\s02-spike
.\check-prerequisites.ps1
```

Outputnya contains: fitur opsional, driver IPP yang tersedia, printer, port, spooler, dan
apakah port 47633 free. **Copy semua output-nya** — ini salah satu bahan yang Kakak kirim
ke saya.

## Langkah 3 — install printer

Jalankan satu per satu. Kalau yang pertama gagal, coba yang berikutnya. Tiap script
membersihkan printer lama dengan nama yang sama dulu, jadi aman diulang.

```powershell
.\install-method1-add-printer.ps1
```

Kalau gagal,Pesan error-nya akan muncul. Lanjut:

```powershell
.\install-method2-add-printerport.ps1
.\install-method3-printui.ps1
.\install-method4-hostnames.ps1
```

Catat **metode mana yang berhasil** dan pesan error-nya kalau gagal.

## Langkah 4 — print

- Dari **Word**: dokumen 2 halaman, lalu File → Print → pilih printer "rusty-printer spike"
  → Print. (Kalau tidak ada pilihan duplex, itu wajar — atributnya belum kita iklankan.)
- Dari **browser** (Chrome/Edge): buka PDF apa saja, Ctrl+P, pilih printer yang sama.
- Dari **Paint / Photos**: print juga.

Setelah selesai, baca log:

```powershell
Get-Content .\spike.log -Tail 150
```

Lalu cek file yang masuk:

```powershell
Get-ChildItem .\spool | Select-Object Name, Length
```

## Langkah 5 — kirim ke saya

Yang perlu Kakak kirim (boleh langsung copy-paste):

1. Output `check-prerequisites.ps1`
2. Output dari script install yang **berhasil** (dan yang gagal, kalau ada)
3. `Get-Content .\spike.log -Tail 150`
4. `Get-ChildItem .\spool | Select-Object Name, Length`
5. OS Kakak: Windows 10 atau Windows 11, plus versi (tekan `win + R`, ketik `winver`)

Kalau ada printer "Microsoft Print to PDF" di daftar, itu printer uji yang aman (tidak
perlu kertas).

## Step 6 — bersih-bersih

```powershell
.\cleanup-printers.ps1
```

## Kalau listener-nya gagal start

- "address in use" → ada program lain di port 47633. Ganti port:
  `.\spike.exe --port 47634 --spool .\spool --log .\spike.log`
  lalu jalankan script install dengan `-Port 47634`.
- Windows Firewall memblokir → pilih **Allow access** kalau muncul dialog.
- Kalau `spike.exe` langsung ketutup → buka PowerShell di folder itu dan jalankan
  `.\spike.exe` tanpa argumen, errornya akan tampil.

## Kalau printer tidak muncul di daftar print

`install-method4-hostnames.ps1` mencoba `localhost`, `127.0.0.1` dan nama mesin — biasanya
`localhost` atau `127.0.0.1` yang diterima Windows untuk printer IPP lokal.
