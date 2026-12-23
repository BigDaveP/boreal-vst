# Silent install tests for the Windows installer (run by CI; changes the machine: do not run on a
# computer you use). Every check throws on failure, which fails the CI step.
#
#   powershell -File installer\test-install.ps1 -Version 0.1.0 -NextVersion 0.1.1
#
# Needs target\installer\Boreal-Setup-<Version>.exe and ...-<NextVersion>.exe (installer\build.ps1).
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$NextVersion
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot
$setup = Join-Path $root "target\installer\Boreal-Setup-$Version.exe"
$setupNext = Join-Path $root "target\installer\Boreal-Setup-$NextVersion.exe"
foreach ($exe in $setup, $setupNext) {
    if (-not (Test-Path $exe)) { throw "Missing $exe" }
}

$appId = '886F3237-99C9-40D1-8214-408703C07555'
$uninstallKeys = @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
)
$vst3 = Join-Path $env:CommonProgramW6432 'VST3\Boreal.vst3'
$clap = Join-Path $env:CommonProgramW6432 'CLAP\Boreal.clap'
$app = Join-Path $env:ProgramW6432 'Boreal\Boreal.exe'
$shortcut = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\Bor$([char]0xE9)al.lnk"
$installToml = Join-Path $env:ProgramData 'Boreal\install.toml'
$settings = Join-Path $env:APPDATA 'Boreal\settings.toml'
$settingsText = "# sentinel written by the installer test`r`nmarker = `"keep me`"`r`n"
$logDir = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$vst3FileCount = @(Get-ChildItem -Recurse -File (Join-Path $root 'target\bundled\Boreal.vst3')).Count
$step = 0

function Assert([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw "FAILED: $Message" }
    Write-Host "  ok: $Message"
}

function Run([string]$Exe, [string[]]$Arguments) {
    $p = Start-Process -FilePath $Exe -ArgumentList $Arguments -Wait -PassThru
    Assert ($p.ExitCode -eq 0) "$(Split-Path -Leaf $Exe) $($Arguments -join ' ') exited with code $($p.ExitCode)"
}

function Install([string]$Exe, [string[]]$Extra) {
    $script:step++
    $log = Join-Path $logDir "boreal-install-$script:step.log"
    Run $Exe (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$log") + $Extra)
}

# The entries of "Programs and Features" that are ours: the key is the fixed AppId plus _is1 (found
# in either registry view, so a duplicate in the other view would show).
function Entries {
    $found = @()
    foreach ($key in $uninstallKeys) {
        $found += @(Get-ChildItem $key -ErrorAction SilentlyContinue | ForEach-Object { Get-ItemProperty $_.PSPath } |
            Where-Object { $_.PSChildName -eq "{$appId}_is1" })
    }
    return $found
}

function Uninstall {
    $entries = @(Entries)
    Assert ($entries.Count -eq 1) "exactly one uninstall entry before uninstalling (found $($entries.Count))"
    $entry = $entries[0]
    Assert ($entry.PSChildName -eq "{$appId}_is1") "the entry is the fixed AppId ($($entry.PSChildName))"
    $uninstaller = Join-Path $entry.InstallLocation 'unins000.exe'
    Assert (Test-Path $uninstaller) "the uninstaller exists ($uninstaller)"
    Run $uninstaller @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
    # The uninstaller hands over to a copy of itself: wait until the plugins are gone.
    $deadline = (Get-Date).AddSeconds(60)
    while ((Test-Path $vst3) -or (Test-Path $clap) -or (Test-Path $app) -or (Test-Path $installToml) -or @(Entries).Count -gt 0) {
        if ((Get-Date) -gt $deadline) { break }
        Start-Sleep -Milliseconds 500
    }
}

function Assert-Clean {
    Assert (-not (Test-Path $vst3)) 'no VST3 on the machine'
    Assert (-not (Test-Path $clap)) 'no CLAP on the machine'
    Assert (-not (Test-Path $app)) 'no application on the machine'
    Assert (-not (Test-Path $shortcut)) 'no shortcut in the Start menu'
    Assert (-not (Test-Path $installToml)) 'no install.toml on the machine'
    Assert (@(Entries).Count -eq 0) 'no uninstall entry'
}

function Assert-Language([string]$Code) {
    Assert (Test-Path $installToml) 'install.toml exists'
    $text = (Get-Content -Raw $installToml).Trim()
    Assert ($text -eq "language = `"$Code`"") "install.toml says language = `"$Code`" (found: $text)"
}

function Assert-Plugins {
    Assert (Test-Path $vst3 -PathType Container) "the VST3 bundle folder is at $vst3"
    $n = @(Get-ChildItem -Recurse -File $vst3).Count
    Assert ($n -eq $vst3FileCount) "all $vst3FileCount files of the VST3 bundle are installed (found $n)"
    Assert (Test-Path $clap -PathType Leaf) "the CLAP is at $clap"
    Assert ((Get-Item $clap).Length -gt 0) 'the CLAP is not empty'
    Assert (Test-Path $app -PathType Leaf) "the application is at $app"
    Assert (Test-Path $shortcut -PathType Leaf) 'the application is in the Start menu'
}

function Test-Language([string]$Lang, [string]$Code) {
    Write-Host "== /LANG=${Lang}: install, then uninstall"
    Install $setup @("/LANG=$Lang")
    Assert-Plugins
    Assert-Language $Code
    New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
    Set-Content -Path $settings -Value $settingsText -NoNewline
    Uninstall
    Assert-Clean
    Assert (Test-Path $settings) 'the uninstaller left settings.toml (the calibration) alone'
    Assert ((Get-Content -Raw $settings) -eq $settingsText) 'settings.toml is unchanged'
    Remove-Item $settings
}

try {
    Write-Host '== start from a clean machine'
    Assert-Clean

    Test-Language 'french' 'fr'
    Test-Language 'english' 'en'

    Write-Host '== upgrade: a newer version over the installed one'
    Install $setup @('/LANG=french')
    $before = @(Entries)
    Assert ($before.Count -eq 1) 'one uninstall entry after the first install'
    Assert ($before[0].DisplayVersion -eq $Version) "the installed version is $Version"
    Install $setupNext @('/LANG=english')
    $after = @(Entries)
    Assert ($after.Count -eq 1) "still one uninstall entry after the upgrade (found $($after.Count))"
    Assert ($after[0].DisplayVersion -eq $NextVersion) "the installed version is now $NextVersion"
    Assert-Plugins
    Assert-Language 'en'
    Uninstall
    Assert-Clean

    Write-Host '== /COMPONENTS=vst3: only the VST3'
    Install $setup @('/LANG=english', '/COMPONENTS=vst3')
    Assert (Test-Path $vst3 -PathType Container) 'the VST3 is installed'
    Assert ((@(Get-ChildItem -Recurse -File $vst3).Count) -eq $vst3FileCount) 'the whole VST3 bundle is installed'
    Assert (-not (Test-Path $clap)) 'the CLAP is not installed'
    Assert (-not (Test-Path $app)) 'the application is not installed'
    Assert-Language 'en'
    Uninstall
    Assert-Clean

    Write-Host 'All installer tests passed.'
}
finally {
    # Leave nothing behind if a check failed halfway.
    if (@(Entries).Count -gt 0) {
        try { Uninstall } catch { Write-Host "cleanup: $_" }
    }
    Get-ChildItem $logDir -Filter 'boreal-install-*.log' -ErrorAction SilentlyContinue | ForEach-Object {
        Write-Host "--- $($_.Name) (last lines)"
        Get-Content $_.FullName -Tail 8
    }
}
