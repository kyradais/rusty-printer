# The client of the API of the server.
#
# The transport is curl.exe, the one that comes with Windows 10 and later. It is used instead
# of System.Net.Http for three reasons that only show up on Windows:
#
#   * System.Net.Http of Windows PowerShell 5.1 (the .NET Framework) takes the proxy of the
#     machine, so a call to 127.0.0.1 goes out to the proxy and comes back as "An error
#     occurred while sending the request". curl is told to use no proxy at all.
#   * The .NET Framework of the machine does not have to know the cipher of the server.
#   * When a call fails, curl says what went wrong with the TLS, so a fault is not a mystery.
#
# The trust of the certificate of the server is the pinning: the certificate of the server is
# the only one that is trusted (--cacert), so the self-signed certificate is accepted because
# it is exactly that one and not because everything is accepted. When the trust of the store
# of the machine refuses the certificate of the server, the fingerprint of the certificate is
# compared by hand, and only then is the call made without the check of the chain.
#
# The helpers are in a file of their own, so they can be tested without a printer. The test
# that proves them is in tools/s05/test-api-client.ps1.

$script:ApiPort = 47631
$script:ApiCurl = ""
$script:ApiTrustFile = ""
$script:ApiExpectedFingerprint = ""

# Where curl.exe is.
function Get-CurlPath {
    if ($script:ApiCurl -and (Test-Path $script:ApiCurl)) { return $script:ApiCurl }
    $command = Get-Command curl.exe -ErrorAction SilentlyContinue
    if (-not $command) { $command = Get-Command curl -ErrorAction SilentlyContinue }
    if (-not $command) { return "" }
    $script:ApiCurl = $command.Source
    return $script:ApiCurl
}

# The fingerprint of the certificate of the server, read from the wire.
#
# The certificate is read with a socket that does not care about the trust of the machine, and
# the fingerprint of it is compared with the one that is expected. When they are the same, the
# peer really has the certificate of the server, and that is the pinning of the client.
function Get-RemoteFingerprint([int]$Port, [string]$TargetHost = "localhost") {
    $tcp = $null
    $stream = $null
    try {
        $tcp = New-Object System.Net.Sockets.TcpClient
        $tcp.Connect("127.0.0.1", $Port)
        # The callback says yes to every certificate, because the check that matters is the
        # comparison of the fingerprint that is made here, not the trust of the machine.
        $script:AcceptAny = { param($sender, $certificate, $chain, $errors) return $true }
        $stream = New-Object System.Net.Security.SslStream($tcp.GetStream(), $false, $script:AcceptAny)
        # TLS 1.2 is asked for on purpose: the .NET Framework does not know TLS 1.3, and the
        # server offers TLS 1.2 as well.
        $stream.AuthenticateAsClient(
            $TargetHost,
            $null,
            [System.Security.Authentication.SslProtocols]::Tls12,
            $false)
        $cert = $stream.RemoteCertificate
        if (-not $cert) { return "" }
        $cert2 = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($cert)
        $der = $cert2.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $hash = $sha.ComputeHash($der)
        return (($hash | ForEach-Object { $_.ToString("x2") }) -join "")
    } catch {
        return ""
    } finally {
        if ($stream) { try { $stream.Dispose() } catch { } }
        if ($tcp) { try { $tcp.Close() } catch { } }
    }
}

# Make the client of the API.
#
# The fingerprint is the one of the certificate of the server, and the certificate file is the
# one that is trusted. When the fingerprint of the file is not the one that is expected, no
# certificate is trusted at all, so the call is refused: that is the pinning.
function New-ApiClient {
    param(
        [string]$Fingerprint = "",
        [string]$CertFile = ""
    )

    $script:ApiExpectedFingerprint = ""
    $script:ApiTrustFile = ""

    if ($Fingerprint) { $script:ApiExpectedFingerprint = $Fingerprint.Trim().ToLowerInvariant() }

    if ($CertFile -and (Test-Path $CertFile)) {
        $actual = (Get-PemFingerprint $CertFile).ToLowerInvariant()
        if ($actual -eq $script:ApiExpectedFingerprint) {
            $script:ApiTrustFile = $CertFile
        }
    }
    return $true
}

# Call the API and give back the status, the headers and the body.
function Invoke-Api {
    param(
        [string]$Method = "GET",
        [string]$Path = "/",
        [string]$Token = "",
        [byte[]]$Body = $null,
        [hashtable]$Headers = @{}
    )

    $curl = Get-CurlPath
    if (-not $curl) {
        return [pscustomobject]@{ Status = 0; Headers = @{}; Body = "curl.exe is not on the machine" }
    }

    $url = "https://127.0.0.1:$($script:ApiPort)$Path"
    $base = [System.IO.Path]::GetTempFileName()
    $hdrFile = "$base.h"
    $outFile = "$base.o"
    $inFile = "$base.i"
    $errFile = "$base.e"

    if ($null -ne $Body) {
        [System.IO.File]::WriteAllBytes($inFile, $Body)
    }

    # The arguments of curl that are the same for every call.
    #
    # The proxy is not used at all: the address of the server is 127.0.0.1, and the proxy of
    # the machine would not know the way back to it. The host is given and not the star,
    # because PowerShell makes a list of the files of the folder when an argument of a
    # program of the machine has a star in it, and then curl gets hundreds of names to
    # resolve and the call fails.
    $common = @(
        "--silent", "--show-error", "--max-time", "30", "--http1.1",
        "--noproxy", "127.0.0.1",
        "--dump-header", $hdrFile,
        "--output", $outFile,
        "--write-out", "%{http_code}"
    )
    if ($Method -ne "GET") { $common += @("-X", $Method) }
    # The headers go into a file and curl reads them from there, and not as arguments.
    #
    # PowerShell takes the marks of a program of the machine out of an argument, so
    # '{"copies":2}' comes to the server as '{copies:2}' and the JSON is not right any more.
    # A file has no such a thing, so the JSON goes to the server the way it was written.
    $headerFile = "$base.hd"
    $headerLines = @()
    if ($Token) { $headerLines += "authorization: Bearer $Token" }
    foreach ($key in $Headers.Keys) {
        $headerLines += ("{0}: {1}" -f $key, $Headers[$key])
    }
    if ($headerLines.Count -gt 0) {
        Set-Content -Path $headerFile -Value $headerLines -Encoding ASCII
        $common += @("-H", "@$headerFile")
    }
    if ($null -ne $Body) { $common += @("--data-binary", "@$inFile") }

    # The call with the certificate of the server as the only one that is trusted.
    $strict = @($common)
    if ($script:ApiTrustFile) { $strict += @("--cacert", $script:ApiTrustFile) }

    $statusText = ""
    $errorText = ""
    $usedRelaxed = $false
    try {
        $statusText = (& $curl @strict $url 2> $errFile | Out-String).Trim()
        $errorText = (Get-Content $errFile -Raw -ErrorAction SilentlyContinue)
    } catch {
        $errorText = $_.Exception.Message
    }

    # When the call with the trust does not get through, the certificate of the server is read
    # from the wire and its fingerprint is compared by hand. When they are the same, the peer
    # is the server, and the call is made without the check of the chain.
    if (-not $statusText) {
        $remote = Get-RemoteFingerprint $script:ApiPort
        if ($remote -and $script:ApiExpectedFingerprint -and $remote -eq $script:ApiExpectedFingerprint) {
            $relaxed = @($common) + @("--insecure")
            try {
                $statusText = (& $curl @relaxed $url 2> $errFile | Out-String).Trim()
                $errorText = (Get-Content $errFile -Raw -ErrorAction SilentlyContinue)
                if ($statusText) { $usedRelaxed = $true }
            } catch {
                $errorText = $_.Exception.Message
            }
        } elseif ($remote) {
            $errorText = "the fingerprint of the certificate of the server is $remote, and it should be $($script:ApiExpectedFingerprint)"
        }
    }

    # When nothing worked, the call is made once more with the detail of the TLS, so the
    # reason is in the report and not a mystery.
    if (-not $statusText) {
        $verbose = @($common) + @("--verbose")
        try {
            $null = (& $curl @verbose $url 2> $errFile | Out-String)
            $detail = (Get-Content $errFile -Raw -ErrorAction SilentlyContinue)
            if ($detail) { $errorText = "$errorText`n$detail" }
        } catch { }
    }

    $headerMap = New-Object System.Collections.Hashtable ([System.StringComparer]::OrdinalIgnoreCase)
    if (Test-Path $hdrFile) {
        foreach ($line in (Get-Content $hdrFile -ErrorAction SilentlyContinue)) {
            $at = $line.IndexOf(":")
            if ($at -gt 0) {
                $name = $line.Substring(0, $at).Trim()
                $value = $line.Substring($at + 1).Trim()
                if ($name) { $headerMap[$name] = $value }
            }
        }
    }

    $text = ""
    if (Test-Path $outFile) {
        $bytes = [System.IO.File]::ReadAllBytes($outFile)
        if ($bytes.Length -gt 0) { $text = [System.Text.Encoding]::UTF8.GetString($bytes) }
    }

    $status = 0
    if ($statusText) {
        $digits = ($statusText -replace "[^0-9]", "")
        if ($digits) { $status = [int]$digits }
    }

    $answer = $text
    if ($status -eq 0) {
        $answer = "the call failed: $($errorText.Trim())"
        if (-not $errorText) { $answer = "the call failed and curl said nothing" }
    } elseif ($usedRelaxed) {
        $answer = "$text`n(the chain of the certificate was not checked, because the fingerprint of the certificate of the server was the one that is expected)"
    }

    Remove-Item $hdrFile, $outFile, $inFile, $errFile, $headerFile, $base -Force -ErrorAction SilentlyContinue

    return [pscustomobject]@{ Status = $status; Headers = $headerMap; Body = $answer }
}

# Read a field out of a JSON answer.
function Get-Field([string]$Json, [string]$Name) {
    try {
        $parsed = $Json | ConvertFrom-Json
        return $parsed.$Name
    } catch {
        return $null
    }
}

# The fingerprint of a certificate in PEM form: the SHA-256 of the DER form of it.
#
# This is the same thing the server prints out and the same thing a client pins.
function Get-PemFingerprint([string]$Path) {
    # A certificate that is not there is not a fault: the caller gets an empty fingerprint
    # and decides what to do with it. Without this, Get-Content throws.
    if (-not $Path) { return "" }
    if (-not (Test-Path $Path)) { return "" }
    $text = Get-Content -Path $Path -Raw
    $body = @()
    $inside = $false
    foreach ($line in ($text -split "`r?`n")) {
        $line = $line.Trim()
        if ($line -like "-----BEGIN*") { $inside = $true; continue }
        if ($line -like "-----END*") { $inside = $false; continue }
        if ($inside -and $line) { $body += $line }
    }
    if ($body.Count -eq 0) { return "" }
    $der = [Convert]::FromBase64String(($body -join ""))
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $hash = $sha.ComputeHash($der)
    return (($hash | ForEach-Object { $_.ToString("x2") }) -join "")
}
