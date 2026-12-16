<#
.SYNOPSIS
    S02 spike: send a test document to the spike, so the loopback is proven
    without a Windows printer.

.DESCRIPTION
    Sends a Print-Job to the spike over HTTP and shows what came back. This
    proves that the listener and the codec work; it does not prove that
    Windows can reach the listener. That is what the install scripts and the
    real print test are for.

    Run this in a normal PowerShell, the spike must be running.

.EXAMPLE
    .\send-test-job.ps1
    .\send-test-job.ps1 -Port 47633 -Format "application/pdf"
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [string]$Format = "application/pdf",
    [string]$OutputFile = ""
)

$ErrorActionPreference = "Stop"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

# A tiny valid PDF, so the test needs no file on the disk.
$pdf = "%PDF-1.4" + "`n" +
       "% rusty-printer S02 test document" + "`n" +
       "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj" + "`n" +
       "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj" + "`n" +
       "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]>>endobj" + "`n" +
       "trailer<</Root 1 0 R>>" + "`n" +
       "%%EOF"

$pdfBytes = [System.Text.Encoding]::GetEncoding(28591).GetBytes($pdf)

# The IPP header: version 1.1, operation Print-Job (0x0002), request-id 1.
$header = [byte[]]@(
    0x01, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01
)


function New-Attribute($tag, $name, $value) {
    $nameBytes = [System.Text.Encoding]::GetEncoding(28591).GetBytes($name)
    $valueBytes = [System.Text.Encoding]::GetEncoding(28591).GetBytes($value)
    $out = [System.Collections.Generic.List[byte]]::new()
    $out.Add([byte]$tag)
    # The name length and the value length are two bytes each, big endian.
    $out.Add([byte][math]::Floor($nameBytes.Length / 256))
    $out.Add([byte]($nameBytes.Length % 256))
    foreach ($b in $nameBytes) { $out.Add([byte]$b) }
    $out.Add([byte][math]::Floor($valueBytes.Length / 256))
    $out.Add([byte]($valueBytes.Length % 256))
    foreach ($b in $valueBytes) { $out.Add([byte]$b) }
    return ,$out.ToArray()
}

Write-Section "building the Print-Job request"
$body = [System.Collections.Generic.List[byte]]::new()
foreach ($b in $header) { $body.Add([byte]$b) }

# Operation group (0x01)
$body.Add(0x01)
# attributes-charset, charset tag (0x47)
foreach ($b in (New-Attribute 0x47 "attributes-charset" "utf-8")) { $body.Add([byte]$b) }
# attributes-natural-language, naturalLanguage tag (0x48)
foreach ($b in (New-Attribute 0x48 "attributes-natural-language" "en-us")) { $body.Add([byte]$b) }
# printer-uri, uri tag (0x45)
foreach ($b in (New-Attribute 0x45 "printer-uri" "http://127.0.0.1:$Port/p/1")) { $body.Add([byte]$b) }
# document-format, mimeMediaType tag (0x49)
foreach ($b in (New-Attribute 0x49 "document-format" $Format)) { $body.Add([byte]$b) }
# document-name, nameWithoutLanguage tag (0x42)
foreach ($b in (New-Attribute 0x42 "document-name" "spike-test.pdf")) { $body.Add([byte]$b) }
# end of the attributes (0x03)
$body.Add(0x03)
# the document data
foreach ($b in $pdfBytes) { $body.Add([byte]$b) }

$request = $body.ToArray()

Write-Section "sending it to http://127.0.0.1:$Port/p/1"
Write-Output "request length: $($request.Length) bytes"
Write-Output "document length: $($pdfBytes.Length) bytes"

if ($OutputFile) {
    [System.IO.File]::WriteAllBytes($OutputFile, $request)
    Write-Output "the request was written to $OutputFile"
}

try {
    $response = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/p/1" -Method Post -Body $request -ContentType "application/ipp" -UseBasicParsing
    Write-Output "http status: $($response.StatusCode)"
    $bytes = $response.Content
    if ($bytes -is [string]) {
        $bytes = [System.Text.Encoding]::GetEncoding(28591).GetBytes($bytes)
    }
    Write-Output "response length: $($bytes.Length) bytes"
    $ippStatus = [System.Net.IPAddress]::NetworkToHostOrder([BitConverter]::ToInt16($bytes, 2))
    Write-Output "the status code of the response: 0x$('{0:x4}' -f $ippStatus)"
    Write-Output ""
    Write-Output "the response in hex:"
    for ($i = 0; $i -lt $bytes.Length; $i += 16) {
        $chunk = $bytes[$i..([math]::Min($i + 15, $bytes.Length - 1))]
        $hex = ($chunk | ForEach-Object { "{0:x2}" -f $_ }) -join " "
        Write-Output ("  {0:x4}  {1}" -f $i, $hex)
    }
} catch {
    Write-Output "RESULT: FAILED"
    Write-Output "  message: $($_.Exception.Message)"
    Write-Output "  is the spike running? Start it with:"
    Write-Output "    cargo run -p rusty-client --bin spike -- --port $Port"
}
