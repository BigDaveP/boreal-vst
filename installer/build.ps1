# Builds the Windows installer: target\installer\Boreal-Setup-<Version>.exe
# Used by CI (.github/workflows/ci.yml) and by the release workflow.
#
#   powershell -File installer\build.ps1 -Version 0.1.0
#
# Needs target\bundled\Boreal.vst3 and Boreal.clap (cargo xtask bundle boreal-plugin --release),
# target\bundled\Boreal.exe (cargo build -p boreal-app --release --features asio, then copied there)
# and Inno Setup 6 (preinstalled on windows-latest; installed with Chocolatey otherwise).
param(
    [Parameter(Mandatory = $true)][string]$Version
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ($Version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') {
    throw "Version '$Version' is not numeric (x.y.z): Inno Setup's version information needs numbers only."
}
$root = Split-Path -Parent $PSScriptRoot
foreach ($required in 'LICENSE', 'target\bundled\Boreal.vst3', 'target\bundled\Boreal.clap', 'target\bundled\Boreal.exe', 'installer\assets\boreal.ico') {
    if (-not (Test-Path (Join-Path $root $required))) {
        throw "Missing ${required}: the installer cannot be built without it."
    }
}

function Find-Iscc {
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($dir in ${env:ProgramFiles(x86)}, $env:ProgramFiles, "$env:LOCALAPPDATA\Programs") {
        if (-not $dir) { continue }
        $candidate = Join-Path $dir 'Inno Setup 6\ISCC.exe'
        if (Test-Path $candidate) { return $candidate }
    }
    return $null
}

$iscc = Find-Iscc
if (-not $iscc) {
    Write-Host 'Inno Setup 6 not found: installing it with Chocolatey'
    choco install innosetup --no-progress -y
    if ($LASTEXITCODE -ne 0) { throw "choco install innosetup failed ($LASTEXITCODE)" }
    $iscc = Find-Iscc
    if (-not $iscc) { throw 'Inno Setup 6 was installed but ISCC.exe was not found.' }
}

Write-Host "ISCC: $iscc"
& $iscc "/DAppVersion=$Version" (Join-Path $root 'installer\boreal.iss')
if ($LASTEXITCODE -ne 0) { throw "iscc failed ($LASTEXITCODE)" }

$exe = Join-Path $root "target\installer\Boreal-Setup-$Version.exe"
if (-not (Test-Path $exe)) { throw "iscc succeeded but $exe does not exist." }
Write-Host "Built $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)"
