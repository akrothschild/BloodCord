# Run in a separate PowerShell process from this project.
param([switch]$SideBySide)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (!$SideBySide -or !(Test-Path bloodcord_native_062.dll)) { & "$PSScriptRoot/build-media.ps1" }
$output = '../BloodCord-0.6.2.exe'
$env:PATH="$PSScriptRoot;$env:PATH"
$env:BLOOD_DB="$PWD/.tools/db"
$env:LOCALAPPDATA="$PWD/.tools"
$env:TEMP="$PWD/.tools"
$env:TMP=$env:TEMP
$blood="$PWD/.tools/bin/blood.exe"
$env:PATH="$PWD/.tools/llvm/bin;$env:PATH"
$env:BLOOD_JOBS=3
$vc="C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC\14.44.35207"
$sdk="C:\Program Files (x86)\Windows Kits\10"
$env:LIB="$vc\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
$env:INCLUDE="$vc\include;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\shared;$sdk\Include\10.0.26100.0\ucrt"
Set-Location client

function Invoke-BloodTool {
    & $blood @args
    if ($LASTEXITCODE -ne 0) { throw "Blood failed with exit code $LASTEXITCODE" }
}
Invoke-BloodTool check
Invoke-BloodTool lint
$env:BLOOD_TEST_COHORT='0'
Invoke-BloodTool test
Invoke-BloodTool build client.smoke.main -o ../.tools/smoke.exe
& ../.tools/smoke.exe
if ($LASTEXITCODE -ne 0) { throw 'Headless verification failed' }
Invoke-BloodTool build client.main -o $output
& $output --check-media
if ($LASTEXITCODE -ne 0) { throw "Synthetic media check failed ($LASTEXITCODE)" }
& "$vc\bin\Hostx64\x64\editbin.exe" /NOLOGO /SUBSYSTEM:WINDOWS $output
if ($LASTEXITCODE -ne 0) { throw 'Could not set Windows subsystem' }
& "$PSScriptRoot/assets/embed.ps1" $output
