# The client of the API of the server.
#
# The certificate of the server is self-signed, so it is not in the store of Windows. Instead
# of accepting every certificate, the callback checks the fingerprint: that is the pinning the
# client does, and it is proved here.
#
# The helpers are in a file of their own, so they can be tested without a printer. The test
# that proves them is in tools/s05/test-api-client.ps1.

$script:ApiClient = $null
$script:ExpectedFingerprint = ""

# The port of the API.
#
# It is a variable of its own and not a parameter of the functions, because the functions are
# called from many places and the port is always the same. The caller sets it once.
$script:ApiPort = 47631

function New-ApiClient([string]$Fingerprint) {
    Add-Type -AssemblyName System.Net.Http
    $script:ExpectedFingerprint = $Fingerprint

    # The check of the certificate is a method of C#, and not a script block of PowerShell.
    #
    # The callback of the TLS runs on a thread of .NET that has no runspace of PowerShell, so
    # a script block in it fails with "There is no Runspace available to run scripts in this
    # thread" and the handshake of the TLS never finishes. This is not a fault of the server:
    # it is a fault of the way the callback was written, and it is the same on Windows
    # PowerShell 5.1 as on PowerShell 7.
    if (-not ("RustyPinnedHandler" -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Net.Http;
using System.Net.Security;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;

public static class RustyPinnedHandler
{
    // A handler that only trusts the certificate whose fingerprint is the one given.
    //
    // The fingerprint is the SHA-256 of the DER form of the certificate, in hex in small
    // letters, without the colons. That is the same form the server prints out and the same
    // form the client of rusty-printer pins.
    public static HttpClientHandler Make(string fingerprint)
    {
        HttpClientHandler handler = new HttpClientHandler();
        string expected = (fingerprint ?? "").ToLowerInvariant();
        // The type of the callback is written out, because it is not the same on .NET
        // Framework (Windows PowerShell 5.1) as on .NET Core (PowerShell 7): the first one
        // wants a X509Certificate and the second one a X509Certificate2.
        handler.ServerCertificateCustomValidationCallback = (HttpRequestMessage message,
            X509Certificate2 certificate, X509Chain chain, SslPolicyErrors errors) =>
        {
            if (certificate == null) { return false; }
            try
            {
                byte[] der = certificate.Export(X509ContentType.Cert);
                string hex;
                using (SHA256 sha = SHA256.Create())
                {
                    byte[] hash = sha.ComputeHash(der);
                    hex = BitConverter.ToString(hash).Replace("-", "").ToLowerInvariant();
                }
                return hex == expected;
            }
            catch
            {
                return false;
            }
        };
        return handler;
    }
}
"@
    }

    $handler = [RustyPinnedHandler]::Make($Fingerprint)
    $client = New-Object System.Net.Http.HttpClient($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(30)
    return $client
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

    $url = "https://127.0.0.1:$($script:ApiPort)$Path"
    $request = New-Object System.Net.Http.HttpRequestMessage(
        [System.Net.Http.HttpMethod]::new($Method), $url)

    if ($Token) {
        [void]$request.Headers.TryAddWithoutValidation("authorization", "Bearer $Token")
    }
    foreach ($key in $Headers.Keys) {
        [void]$request.Headers.TryAddWithoutValidation($key, [string]$Headers[$key])
    }

    if ($null -ne $Body) {
        $content = [System.Net.Http.ByteArrayContent]::new($Body)
        # The type of the body is given by the caller. A document is a PDF, but the pairing
        # is JSON, and the server refuses a body that does not have the type it wants.
        $bodyType = "application/pdf"
        foreach ($key in $Headers.Keys) {
            if ($key.ToLower() -eq "content-type") { $bodyType = [string]$Headers[$key] }
        }
        $content.Headers.TryAddWithoutValidation("content-type", $bodyType)
        $request.Content = $content
    }

    try {
        $answer = $script:ApiClient.SendAsync($request).GetAwaiter().GetResult()
    } catch {
        return [pscustomobject]@{ Status = 0; Headers = @{}; Body = "the call failed: $($_.Exception.Message)" }
    }

    $text = $answer.Content.ReadAsStringAsync().GetAwaiter().GetResult()
    $headerMap = @{}
    foreach ($h in $answer.Headers) { $headerMap[$h.Key] = ($h.Value -join ", ") }
    foreach ($h in $answer.Content.Headers) { $headerMap[$h.Key] = ($h.Value -join ", ") }

    return [pscustomobject]@{ Status = [int]$answer.StatusCode; Headers = $headerMap; Body = $text }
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
