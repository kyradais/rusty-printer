# Parse every PowerShell script of the repository and fail when one of them has an error.
#
# The scripts of the tools are run by hand on a Windows machine, so a parser error in one of
# them costs a whole run and gives nothing back. This check catches that on the build
# machine instead. It only parses: nothing is executed.

param(
    # The folder that is searched for the scripts.
    [string]$Root = "tools"
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$target = Join-Path $repoRoot $Root

if (-not (Test-Path $target)) {
    Write-Output "there is no folder '$Root' in the repository"
    exit 0
}

$scripts = @(Get-ChildItem -Path $target -Recurse -Filter "*.ps1" | Sort-Object FullName)
if ($scripts.Count -eq 0) {
    Write-Output "there are no PowerShell scripts to check"
    exit 0
}

$broken = 0
foreach ($script in $scripts) {
    $errors = $null
    $tokens = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile(
        $script.FullName, [ref]$tokens, [ref]$errors)

    $relative = $script.FullName.Substring($repoRoot.Length).TrimStart('/', '\')
    if ($errors.Count -gt 0) {
        $broken = $broken + 1
        Write-Output "BROKEN $relative"
        foreach ($error in $errors) {
            Write-Output ("  line {0}: {1}" -f $error.Extent.StartLineNumber, $error.Message)
        }
    } else {
        Write-Output "ok      $relative"
    }
}

Write-Output ""
Write-Output "$($scripts.Count) scripts checked, $broken broken"
if ($broken -gt 0) { exit 1 }
exit 0
