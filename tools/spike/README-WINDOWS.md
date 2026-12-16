# S02 SPIKE — cara paling simple

## Yang Kakak lakukan

**1. Unzip** paket ini di Windows (Extract All).

**2. Klik dua kali `run-spike.cmd`**.

**3. Kalau muncul permintaan izin administrator → pilih "Yes".**

Selesai. Tunggu sampai muncul tulisan hijau di bagian bawah:

```
==> done
    result folder: C:\...\s02-spike\result
    zip:           C:\...\s02-spike\result.zip
    size:          12345 bytes
```

**4. Kirim `result.zip` ke saya.**

Kalau `report.txt` bilang `print job: NOT completed`, berarti Windows gagal mengirim
job itu — itu yang perlu saya perbaiki. Kirim saja, apa adanya.

Kalau jendela hitam muncul lalu hilang, itu normal. Kalau tidak ada prompt UAC, klik kanan
`run-spike.cmd` → **Run as administrator**.

---

## Apa yang dilakukan `run-spike.cmd`

Semuanya otomatis, berurutan:

| | Langkah | Hasil |
|---|---|---|
| 0 | kalau `ippmon.dll` hilang: perbaiki dulu stack printing (DISM + SFC) | layar |
| 1 | cek mesin: versi Windows, fitur opsional, driver IPP, spooler, port | `result\report.txt` |
| 2 | nyalakan `spike.exe` (listener IPP di `127.0.0.1:47633`) | `result\spike.log` |
| 3 | coba 5 cara install printer, cek port monitor-nya, sampai ada yang benar | `result\report.txt` |
| 3b | baca event log PrintService + cek status job di spooler | `result\report.txt` |
| 4 | print 1 halaman uji lewat spooler Windows + kirim 1 job IPP langsung | `result\spike.log` |
| 5 | matikan `spike.exe` | — |
| 6 | kumpulkan semuanya | `result\report.txt`, `result\spike.log`, `result\printers.txt`, `result\ports.txt`, `result\spool\` |
| 7 | zip | **`result.zip`** |

## Isi folder `result`

```
result.zip
└── result/
    ├── report.txt      ← versi Windows, fitur, driver, hasil tiap cara install, pesan error
    ├── spike.log       ← setiap request IPP yang masuk: header, atribut, format, hex dump
    ├── printers.txt    ← daftar printer
    ├── ports.txt       ← daftar port printer
    └── spool/          ← file dokumen yang berhasil diterima (job-1.bin, ...)
```

`report.txt` dan `spike.log` adalah dua hal yang paling penting.

---

## Kalau gagal

### "listener: DID NOT START"
Port 47633 dipakai program lain. Jalankan ulang dengan port lain:

```powershell
.\run-spike.cmd -Port 47634
```

### "PRINTER NOT INSTALLED with an IPP port by any method"
`report.txt` berisi pesan error dari keempat cara. Kirim saja `result.zip` — errornya
saya baca dan perbaiki script-nya.

### "the IPP port monitor (ippmon.dll) is MISSING"

Ini yang membuat run 6 gagal. `Microsoft IPP Class Driver` (ippclass.dll) hanya bisa
mengirim job lewat **IPP port monitor** (ippmon.dll). Tanpa file itu, printer muncul
di daftar tapi job dibuang seketika tanpa pesan.

`run-spike.cmd` sudah otomatis menjalankan `repair-printing-components.ps1` kalau
file itu hilang, jadi biasanya cukup klik dua kali dan tunggu.

Kalau mau manual:

```powershell
.\repair-printing-components.ps1
```

Script itu mematikan dan menyalakan ulang fitur **Internet Printing Client** dengan
payload lengkap, lalu menjalankan DISM `/RestoreHealth` dan SFC `/scannow`. Butuh
puluhan menit.

Kalau `report.txt` bilang fiturnya "Enabled" padahal `ippmon.dll` hilang, itu payload
fitur yang rusak — bukan setting yang salah.

Manual juga bisa:

```powershell
DISM /Online /Enable-Feature /FeatureName:Printing-Foundation-InternetPrinting-Client /All
DISM /Online /Cleanup-Image /RestoreHealth
sfc /scannow
```

Kalau command itu bilang "feature not found", di build Windows Kakak namanya berbeda.
`report.txt` bakal nunjukin nama fitur yang tersedia.

### Mau jalankan manual (untuk yang mau lihat detail)
Jalankan **dua** window PowerShell.

Window 1 (listener):
```powershell
.\spike.exe --port 47633 --spool .\spool --log .\spike.log
```

Window 2 (elevated, satu per satu):
```powershell
.\check-prerequisites.ps1
.\repair-printing-components.ps1
.\install-method5-ipp-port.ps1
.\install-method2-add-printerport.ps1
.\install-method4-hostnames.ps1
.\install-method1-add-printer.ps1
.\install-method3-printui.ps1
```

Urutannya penting: **method 5 (Internet Port) dulu**. Cuma pairing itu yang bisa
mengirim job dengan driver `Microsoft IPP Class Driver`.

Print dari Word, lalu baca log:
```powershell
Get-Content .\spike.log -Tail 150
```

Bersihkan:
```powershell
.\cleanup-printers.ps1
```

---

## Syarat

- Windows 10 atau Windows 11
- PowerShell (bawaan Windows, tidak perlu di-install)
- Hak administrator
- Fitur opsional **Internet Printing Client** — script akan mengecek dan memberi tahu,
  dan `run-spike.cmd` memperbaikinya sendiri kalau `ippmon.dll` hilang

Tidak perlu install Rust, tidak perlu internet, tidak perlu install printer driver tambahan
(kecuali fitur Windows di atas itu).

Kalau ada printer **"Microsoft Print to PDF"** di daftar printer, itu printer uji paling aman
(tidak butuh kertas).
