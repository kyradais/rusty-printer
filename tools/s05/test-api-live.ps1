
param(
    [string]$CertFile,
    [int]$Port = 47631,
    [string]$Pin = "135790",
    # The folder of the data of the server that is being talked to.
    [string]$DataFolder = "/tmp/rusty-s05-live"
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "api-client.ps1")
$script:ApiPort = $Port

$broken = 0
function Check($ok, $what) { if ($ok) { Write-Host "ok      $what" } else { Write-Host "BROKEN  $what"; $script:broken++ } }

$fingerprint = Get-PemFingerprint $CertFile
Write-Host "the fingerprint is $fingerprint"

$script:ApiClient = New-ApiClient -Fingerprint $fingerprint -CertFile $CertFile

$info = Invoke-Api -Method "GET" -Path "/api/v1/info"
Check ($info.Status -eq 200) "the info answers 200 (it is $($info.Status))"
$infoFp = Get-Field $info.Body "fingerprint"
Check ($infoFp -eq $fingerprint) "the fingerprint of the answer is the same as the one of the file"

# a wrong certificate must be refused
$script:ApiClient = New-ApiClient -Fingerprint ("00" * 32) -CertFile $CertFile
$bad = Invoke-Api -Method "GET" -Path "/api/v1/info"
Check ($bad.Status -ne 200) "a wrong fingerprint is refused (it is $($bad.Status))"

# the right one again
$script:ApiClient = New-ApiClient -Fingerprint $fingerprint -CertFile $CertFile

$body = [System.Text.Encoding]::UTF8.GetBytes('{"pin":"' + $Pin + '","client_name":"pwsh test"}')
$pair = Invoke-Api -Method "POST" -Path "/api/v1/pair" -Body $body -Headers @{ "content-type" = "application/json" }
Check ($pair.Status -eq 201) "the pairing answers 201 (it is $($pair.Status))"
$token = Get-Field $pair.Body "token"
Check ($token) "there is a token in the answer"

$profiles = Invoke-Api -Method "GET" -Path "/api/v1/profiles" -Token $token
Check ($profiles.Status -eq 200) "the profiles answer 200 (it is $($profiles.Status))"

$noToken = Invoke-Api -Method "GET" -Path "/api/v1/profiles"
Check ($noToken.Status -eq 401) "a call without a token is refused (it is $($noToken.Status))"

# a job
$pdf = [System.Text.Encoding]::ASCII.GetBytes("%PDF-1.4`n")
$job = Invoke-Api -Method "POST" -Path "/api/v1/profiles/does-not-exist/jobs" -Token $token -Body $pdf
Check ($job.Status -eq 404) "a job to a profile that is not there is 404 (it is $($job.Status))"

# a body that is not a PDF
$notPdf = Invoke-Api -Method "POST" -Path "/api/v1/profiles/does-not-exist/jobs" -Token $token `
    -Body ([System.Text.Encoding]::ASCII.GetBytes("not a pdf"))
Check ($notPdf.Status -eq 415) "a body that is not a PDF is refused (it is $($notPdf.Status))"

# The profile has to be there, so it is made with the command line of the server.
$server = Join-Path $PSScriptRoot "..\..\target\debug\rusty-server"
if (-not (Test-Path $server)) { $server = "./target/debug/rusty-server" }
if (Test-Path $server) {
    # The fake backend of the server knows one printer, and its name is "Fake Printer".
    & $server profile add --name "Live" --printer "Fake Printer" --data-dir $DataFolder | Out-Null
    $listed = & $server profile list --data-dir $dataFolder
    $profileId = ""
    foreach ($line in $listed) {
        if ($line -match "^(.*)\t(on|off)\tLive\t") { $profileId = $Matches[1] }
    }
    Check ($profileId) "the profile is made and its id is read out (it is '$profileId')"

    if ($profileId) {
        $good = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$profileId/jobs" -Token $token `
            -Body $pdf -Headers @{ "x-doc-name" = "test.pdf"; "x-options" = '{"copies":2,"sides":"duplexlong","media":"a4"}' }
        Check ($good.Status -eq 202) "a job is accepted (it is $($good.Status))"
        $jobId = Get-Field $good.Body "job_id"
        Check ($jobId) "the job has a number (it is $jobId)"

        $applied = $good.Headers["X-Applied-Options"]
        if (-not $applied) { $applied = $good.Headers["x-applied-options"] }
        Check ($applied) "there is a header X-Applied-Options (it is '$applied')"

        Start-Sleep -Seconds 2
        $status = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$jobId" -Token $token
        Check ($status.Status -eq 200) "the job can be read (it is $($status.Status))"
        $state = Get-Field $status.Body "state"
        Check ($state -eq "done") "the job is done (it is '$state')"
        $reason = Get-Field $status.Body "reason"
        Write-Host "        the reason of the job is '$reason'"

        # the cancelling of a job that does not exist
        $cancel = Invoke-Api -Method "DELETE" -Path "/api/v1/jobs/999999" -Token $token
        Check ($cancel.Status -ne 200) "the cancelling of a job that is not there is refused (it is $($cancel.Status))"
    }
}

if ($broken -gt 0) { Write-Host ("{0} problems found" -f $broken); exit 1 }
Write-Host "everything is well"
exit 0
