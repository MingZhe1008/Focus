# Build after .\package.ps1. The NSIS compiler is a build-time dependency.
[CmdletBinding()]
param([string]$Makensis = $env:MAKENSIS, [string]$TestRoot)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (!$Makensis) {
    $compiler = Get-Command makensis.exe -ErrorAction SilentlyContinue
    if ($compiler) { $Makensis = $compiler.Source }
    else { $Makensis = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\Bin\makensis.exe' }
}
if (!(Test-Path -LiteralPath $Makensis -PathType Leaf)) { throw 'Specify -Makensis <path to makensis.exe> (NSIS 3.13).' }
$Makensis = (Resolve-Path -LiteralPath $Makensis).Path
$manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Encoding UTF8 -Raw
if ($manifest -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw 'Expected numeric version in Cargo.toml' }
$version = $Matches[1]
$files = 'Focus.exe','WebView2Loader.dll','THIRD-PARTY-NOTICES.txt'
$size = 0
foreach ($file in $files) {
    $size += (Get-Item -LiteralPath (Join-Path $root "dist\$file")).Length
}
$kb = [int][Math]::Ceiling($size / 1024)
$params = @('/V2','/WX','/INPUTCHARSET','UTF8',"/DVERSION=$version","/DSIZE_KB=$kb")
if ($TestRoot) {
    $test = (Resolve-Path -LiteralPath $TestRoot).Path
    if ($test -notmatch '\\Focus-setup-test-([a-f0-9]{32})$' -or $test.Contains('$')) { throw 'Invalid test sandbox' }
    $params += @("/DTESTROOT=$test", "/DTESTID=$($Matches[1])")
    $output = Join-Path $test "Test-$version.exe"
} else {
    $dir = Join-Path $PSScriptRoot 'out'
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    $output = Join-Path $dir "Focus-$version-Setup.exe"
}
$params += @("/DDESTINATION=$output", (Join-Path $PSScriptRoot 'Focus.nsi'))
& $Makensis @params
if ($LASTEXITCODE -ne 0) { throw "NSIS exited with code $LASTEXITCODE." }
Get-Item -LiteralPath $output

