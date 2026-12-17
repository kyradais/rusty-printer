# The test of the client of the API of the server (S05).
#
# The helpers of the client are the part of the manual test that can go wrong in a way that
# only shows up on Windows. So they are tested here, and the test runs on every machine that
# has PowerShell: the fingerprint that PowerShell calculates is compared with the one that the
# server calculates, and the reading of the JSON answer is checked.
#
# The test needs the certificate of a server. It makes one with the server itself when the
# server is given, and otherwise it uses the certificate that is named by -CertFile.
#
# Usage:
#   pwsh -NoProfile -File tools/s05/test-api-client.ps1
#   pwsh -NoProfile -File tools/s05/test-api-client.ps1 -CertFile C:\rusty-s05\data\tls\cert.pem

param(
    # The certificate of the server.
    [string]$CertFile = "",
    # The fingerprint that the server says out loud, when it is known.
    [string]$ExpectedFingerprint = ""
)

$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "api-client.ps1")

$broken = 0

function Check($ok, $what) {
    if ($ok) {
        Write-Host "ok      $what"
    } else {
        Write-Host "BROKEN  $what"
        $script:broken++
    }
}

# ---- the fingerprint of a certificate ----------------------------------------

# The certificate of the server, made here when it is not given, so the test needs nothing
# else. The certificate is self-signed and is only used to calculate a hash of it.
if (-not $CertFile) {
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) ("rusty-s05-cert-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $CertFile = Join-Path $folder "cert.pem"

    # The certificate is made with the same library the server uses, so the test is about the
    # same kind of certificate. When the tool is not there, the test is skipped and says so.
    $tool = Get-Command openssl -ErrorAction SilentlyContinue
    if (-not $tool) {
        Write-Host "openssl is not there, so the fingerprint of a made certificate cannot be checked."
        Write-Host "Give a certificate with -CertFile and the test checks only the reading of the JSON."
        exit 0
    }
    & openssl req -x509 -newkey rsa:2048 -keyout (Join-Path $folder "key.pem") `
        -out $CertFile -days 2 -nodes -subj "/CN=rusty-s05-test" 2>$null
    if (-not (Test-Path $CertFile)) {
        Write-Host "the certificate could not be made, so the test is skipped."
        exit 0
    }
}

$fingerprint = Get-PemFingerprint $CertFile
Check ($fingerprint.Length -eq 64) "the fingerprint is 64 characters of hex (it is $($fingerprint.Length))"
Check ($fingerprint -match "^[0-9a-f]{64}$") "the fingerprint is only hex in small letters"

# The same certificate, read twice, gives the same fingerprint.
$fingerprintAgain = Get-PemFingerprint $CertFile
Check ($fingerprint -eq $fingerprintAgain) "the fingerprint is the same when it is read twice"

# A certificate that is not there gives nothing, and it does not throw.
$missing = Get-PemFingerprint (Join-Path ([System.IO.Path]::GetTempPath()) "rusty-s05-no-such-cert.pem")
Check ($missing -eq "") "a certificate that is not there gives an empty fingerprint"

# The fingerprint of a certificate is the fingerprint of the same bytes, so a change of one
# byte changes it.
$text = Get-Content -Path $CertFile -Raw
$other = [System.IO.Path]::GetTempFileName()
$body = @()
$inside = $false
foreach ($line in ($text -split "`r?`n")) {
    $line = $line.Trim()
    if ($line -like "-----BEGIN*") { $inside = $true; continue }
    if ($line -like "-----END*") { $inside = $false; continue }
    if ($inside -and $line) { $body += $line }
}
$der = [Convert]::FromBase64String(($body -join ""))
$der[10] = $der[10] -bxor 1
[System.IO.File]::WriteAllBytes($other, $der)
$otherPem = $other + ".pem"
$body2 = @()
foreach ($line in ([Convert]::ToBase64String($der) -split "(.{64})")) {
    if ($line) { $body2 += $line }
}
[System.IO.File]::WriteAllText($otherPem, "-----BEGIN CERTIFICATE-----`n" + ($body2 -join "`n") + "`n-----END CERTIFICATE-----`n")
$otherFingerprint = Get-PemFingerprint $otherPem
Check ($otherFingerprint -ne $fingerprint) "one byte that is different gives another fingerprint"
Remove-Item $other -Force -ErrorAction SilentlyContinue
Remove-Item $otherPem -Force -ErrorAction SilentlyContinue

# When the fingerprint of the server is known, it has to be the same one.
if ($ExpectedFingerprint) {
    Check ($fingerprint -eq $ExpectedFingerprint) "the fingerprint of PowerShell is the one of the server"
}

# ---- the reading of the JSON ------------------------------------------------

$answer = '{"job_id":7,"position":2,"token":"abc"}'
Check ((Get-Field $answer "job_id") -eq 7) "the number of a job is read out of the JSON"
Check ((Get-Field $answer "position") -eq 2) "the place in the line is read out of the JSON"
Check ((Get-Field $answer "token") -eq "abc") "the token is read out of the JSON"
Check ($null -eq (Get-Field $answer "nothing")) "a field that is not there gives nothing"
Check ($null -eq (Get-Field "this is not JSON" "job_id")) "a text that is not JSON gives nothing, and does not throw"

# ---- the arguments of curl --------------------------------------------------

# The star in an argument of a program of the machine is a list of the files of the folder
# for PowerShell, so the call gets hundreds of names to resolve and it fails. The client
# gives the host of the server and not the star, and this test keeps it that way.
$clientText = Get-Content -Path (Join-Path $PSScriptRoot "api-client.ps1") -Raw
Check ($clientText -notmatch '--noproxy",\s*"\*"') "the proxy is not switched off with a star"
Check ($clientText -match '--noproxy",\s*"127\.0\.0\.1"') "the proxy is switched off for the host of the server"

# The headers go into a file and not into the arguments of curl.
#
# Windows PowerShell 5.1 takes the marks of a program of the machine out of an argument, so
# '{"copies":2}' comes to the server as '{copies:2}' and the JSON is not right any more. The
# newer PowerShell does not do that, so this fault only shows up on Windows, and the test
# keeps the file of the headers in the client so it cannot come back.
$clientText = Get-Content -Path (Join-Path $PSScriptRoot "api-client.ps1") -Raw
Check ($clientText -match '-H",\s*"@\$headerFile"') "the headers go to curl in a file"
Check ($clientText -notmatch '-H",\s*\("\{0\}: \{1\}"') "the headers are not given as arguments"

# The command that is used is found on the machine, and curl is the one that comes with
# Windows 10 and later.
$curl = Get-Command curl.exe -ErrorAction SilentlyContinue
if (-not $curl) { $curl = Get-Command curl -ErrorAction SilentlyContinue }
Check ($curl) "curl is on the machine"

# ---- the report -------------------------------------------------------------

if ($broken -gt 0) {
    Write-Host ("{0} problems found" -f $broken)
    exit 1
}

Write-Host "everything is well"
exit 0
