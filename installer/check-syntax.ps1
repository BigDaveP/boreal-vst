# Parse-checks every installer\*.ps1 (no execution). Fails on any parse error, e.g. "$name: ..." in a
# double-quoted string, which PowerShell reads as a scope-qualified variable.
#   pwsh -NoProfile -File installer/check-syntax.ps1
$ErrorActionPreference = 'Stop'
$failed = $false
foreach ($file in Get-ChildItem -Path $PSScriptRoot -Filter '*.ps1') {
    $errors = $null
    [System.Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$null, [ref]$errors) | Out-Null
    foreach ($e in $errors) {
        Write-Host "$($file.Name):$($e.Extent.StartLineNumber): $($e.Message)"
        $failed = $true
    }
    if (-not $errors) { Write-Host "ok: $($file.Name)" }
}
if ($failed) { exit 1 }
