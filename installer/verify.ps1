# Verify a separately compiled copy without touching production profiles or shell folders.
[CmdletBinding()]
param([string]$Makensis = $env:MAKENSIS, [string]$TempRoot = [IO.Path]::GetTempPath(), [string]$Python, [switch]$InteractiveCheck)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$testId = [Guid]::NewGuid().ToString('N')
$test = Join-Path (Resolve-Path -LiteralPath $TempRoot).Path "Focus-setup-test-$testId"
$app = Join-Path $test '程序'
$key = "HKCU:\Software\FocusSetupTests-$testId"
$registry = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser','Registry64')
$keyPath = "Software\FocusSetupTests-$testId"
if ($registry.OpenSubKey($keyPath)) { throw 'Test key unexpectedly exists.' }
if (Test-Path -LiteralPath $test) { throw 'Test directory unexpectedly exists.' }
New-Item -ItemType Directory -Path $test | Out-Null
$links = @((Join-Path $test '开始菜单\Focus.lnk'),(Join-Path $test '桌面\Focus.lnk'))
$legacyLinks = @($links | ForEach-Object { Join-Path (Split-Path -Parent $_) 'Focus 搜索.lnk' })
$files = 'Focus.exe','WebView2Loader.dll','THIRD-PARTY-NOTICES.txt'
$uninstaller = Join-Path $app 'Uninstall-Focus.exe'
$marker = Join-Path $app 'unrelated.txt'
function Invoke-FocusTestPackage([string]$Path,[int]$Expected=0,[string]$Directory) {
    if (!(Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Missing test package: $Path" }
    $arguments = '/S'
    if ($Directory) { $arguments += " /D=$Directory" }
    $proc = Start-Process -FilePath $Path -WorkingDirectory $test -WindowStyle Hidden -ArgumentList $arguments -PassThru -Wait
    if ($proc.ExitCode -ne $Expected) { throw "Expected exit $Expected, got $($proc.ExitCode) from $Path" }
}
function Set-FocusLegacyLinks {
    # Reproduce the names and registry layout written by releases before 0.3.4.
    foreach ($link in $links) { Rename-Item -LiteralPath $link -NewName 'Focus 搜索.lnk' }
    $info = $registry.OpenSubKey($keyPath,$true)
    try { $info.DeleteValue('ShortcutName') } finally { $info.Close() }
}
function Assert-FocusLinksUnchanged([hashtable]$Expected) {
    foreach ($link in $Expected.Keys) {
        if ((Get-FileHash -LiteralPath $link).Hash -ne $Expected[$link]) { throw "Modified unrelated shortcut: $link" }
    }
}
function Assert-FocusInstall {
    foreach ($file in $files) {
        $source = Join-Path $root "dist\$file"
        $installed = Join-Path $app $file
        if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $installed).Hash) { throw "$file hash mismatch" }
    }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($link in $links) {
        if (!(Test-Path -LiteralPath $link -PathType Leaf)) { throw "Missing link $link" }
        if ($shell.CreateShortcut($link).TargetPath -ne (Join-Path $app 'Focus.exe')) { throw "Incorrect link $link" }
    }
    $info = $registry.OpenSubKey($keyPath)
    if (!$info) { throw 'Missing private test key.' }
    try {
        if ($info.GetValue('ShortcutName') -ne 'Focus.lnk' -or $info.GetValue('StartLink') -ne 1 -or
            $info.GetValue('DesktopLink') -ne 1) { throw 'Shortcut registration mismatch' }
        if ($info.GetValue('InstallLocation') -ne $app -or $info.GetValue('UninstallString') -ne ('"'+$uninstaller+'"') -or
            $info.GetValue('QuietUninstallString') -ne ('"'+$uninstaller+'" /S')) { throw 'Uninstaller registration mismatch' }
    } finally { $info.Close() }
}
try {
    $package = & (Join-Path $PSScriptRoot 'build.ps1') -Makensis $Makensis -TestRoot $test
    $setup = ($package | Select-Object -Last 1).FullName
    if ((Split-Path -Parent $setup) -ne $test) { throw 'Unexpected test installer destination.' }
    Invoke-FocusTestPackage $setup
    Assert-FocusInstall
    Write-Output 'PASS install, file checksums, shortcuts and registration'
    if ($Python) {
        Push-Location -LiteralPath $root
        try {
            & $Python 'bench/verifyicon.py' (Join-Path $app 'Focus.exe') $setup $uninstaller
            if ($LASTEXITCODE -ne 0) { throw 'Icon resource mismatch.' }
        } finally {
            Pop-Location
        }
    }
    Set-Content -LiteralPath $marker -Encoding UTF8 -Value 'keep'
    $lock = [IO.File]::Open((Join-Path $app 'Focus.exe'),'Open','Read','None')
    try { Invoke-FocusTestPackage $setup 32 } finally { $lock.Close() }
    Assert-FocusInstall
    Write-Output 'PASS busy-file upgrade refused without changing the installation'
    Set-Content -LiteralPath (Join-Path $app 'THIRD-PARTY-NOTICES.txt') -Value 'old file'
    Invoke-FocusTestPackage $setup
    Assert-FocusInstall
    Write-Output 'PASS overwrite upgrade'
    if ($InteractiveCheck) {
        if (!$Python) { throw 'Specify -Python when checking the wizard.' }
        & $Python -B (Join-Path $root 'bench\upgrade.py') $setup $app
        if ($LASTEXITCODE) { throw 'Running Focus upgrade test failed' }
        Assert-FocusInstall
    }
    Set-FocusLegacyLinks
    $oldApp = $app
    $oldMarker = $marker
    $app = Join-Path $test '自定义 软件\Focus'
    $uninstaller = Join-Path $app 'Uninstall-Focus.exe'
    $marker = Join-Path $app 'other.txt'
    if ($InteractiveCheck) {
        $cliArgs = @((Join-Path $root 'bench\setupui.py'), $setup, $app)
        & $Python @cliArgs
        if ($LASTEXITCODE) { throw 'Wizard test failed' }
    } else {
        Invoke-FocusTestPackage $setup 0 $app
    }
    Assert-FocusInstall
    foreach ($link in $legacyLinks) {
        if (Test-Path -LiteralPath $link) { throw "Legacy link was not retired: $link" }
    }
    Write-Output 'PASS legacy desktop and Start menu links migrated to Focus.lnk'
    foreach ($name in $files + 'Uninstall-Focus.exe') {
        if (Test-Path -LiteralPath (Join-Path $oldApp $name)) { throw "Old file not retired: $name" }
    }
    if ((Get-Content -LiteralPath $oldMarker -Raw).Trim() -ne 'keep') { throw 'Previous directory contents changed.' }
    Set-Content -LiteralPath $marker -Encoding UTF8 -Value 'keep'
    Write-Output 'PASS relocation to custom path with Unicode and spaces, links updated, user files preserved'
    Invoke-FocusTestPackage $setup
    Assert-FocusInstall
    Write-Output 'PASS upgrade remembered the custom location'
    Invoke-FocusTestPackage $uninstaller
    for ($i=0;$i -lt 80 -and (Test-Path -LiteralPath $uninstaller);$i++) { Start-Sleep -Milliseconds 125 }
    foreach ($path in @($uninstaller)+$links+@($files|ForEach-Object {Join-Path $app $_})) {
        if (Test-Path -LiteralPath $path) { throw "Unexpected file after uninstall: $path" }
    }
    if ($registry.OpenSubKey($keyPath)) { throw 'Private test key still present.' }
    if ((Get-Content -LiteralPath $marker -Raw).Trim() -ne 'keep') { throw 'Unrelated file was modified.' }
    Write-Output 'PASS uninstall, unrelated file preserved'
    # Confirm an unknown installation is never claimed.
    Set-Content -LiteralPath (Join-Path $app 'Focus.exe') -Value 'unrelated'
    Invoke-FocusTestPackage $setup 80 $app
    if ((Get-Content -LiteralPath (Join-Path $app 'Focus.exe') -Raw).Trim() -ne 'unrelated') { throw 'Existing file overwritten.' }
    Write-Output 'PASS unrelated destination refused'
    $blocked = Join-Path $test 'file-instead-of-dir'
    Set-Content -LiteralPath $blocked -Value 'keep'
    Invoke-FocusTestPackage $setup 5 $blocked
    if ((Get-Content -LiteralPath $blocked -Raw).Trim() -ne 'keep') { throw 'Target file was modified.' }
    Write-Output 'PASS file in place of install directory refused'
    $existing = Join-Path $test '程序 二'
    New-Item -ItemType Directory -Path $existing | Out-Null
    $app = $existing
    $uninstaller = Join-Path $app 'Uninstall-Focus.exe'
    Invoke-FocusTestPackage $setup 0 $existing
    Assert-FocusInstall
    # Registry flags are stale if a user edits or replaces a shortcut.
    $shell = New-Object -ComObject WScript.Shell
    $menu = $shell.CreateShortcut($links[0])
    $menu.TargetPath = $marker
    $menu.Save()
    $desktop = $shell.CreateShortcut($links[1])
    $desktop.Arguments = '--custom'
    $desktop.Save()
    $keep = @{}
    foreach ($link in $links) { $keep[$link] = (Get-FileHash -LiteralPath $link).Hash }
    Invoke-FocusTestPackage $uninstaller
    Assert-FocusLinksUnchanged $keep
    Write-Output 'PASS uninstall preserved replaced and customized Focus.lnk shortcuts'
    if (!(Test-Path -LiteralPath $existing -PathType Container)) { throw 'Existing folder was deleted.' }
    if (Test-Path -LiteralPath (Join-Path $existing 'Focus.exe')) { throw 'Custom installation was not removed.' }
    Write-Output 'PASS direct custom install via /D= and uninstall preserved pre-existing folder'
    foreach ($link in $links) { Rename-Item -LiteralPath $link -NewName 'Saved.lnk' }
    Invoke-FocusTestPackage $setup 0 $existing
    Assert-FocusInstall
    Set-FocusLegacyLinks
    # A same-target Focus.lnk predates migration. The legacy flag applies only
    # to the old name, and even that link is foreign if its target changed.
    Copy-Item -LiteralPath $legacyLinks[0] -Destination $links[0]
    $menu = $shell.CreateShortcut($legacyLinks[0])
    $menu.TargetPath = $marker
    $menu.Save()
    $info = $registry.OpenSubKey($keyPath,$true)
    try { $info.SetValue('DesktopLink',0,[Microsoft.Win32.RegistryValueKind]::DWord) } finally { $info.Close() }
    $keep = @{}
    foreach ($link in $legacyLinks + $links[0]) { $keep[$link] = (Get-FileHash -LiteralPath $link).Hash }
    Invoke-FocusTestPackage $setup
    Assert-FocusLinksUnchanged $keep
    if (Test-Path -LiteralPath $links[1]) { throw 'Upgrade ignored the disabled desktop option.' }
    Invoke-FocusTestPackage $uninstaller
    Assert-FocusLinksUnchanged $keep
    Write-Output 'PASS legacy upgrade respected unrelated links, name collisions and disabled desktop option'
} finally {
    $registry.DeleteSubKey($keyPath,$false)
    $registry.Close()
    # This run alone created the GUID-named directory. Never remove its parent.
    $actual = (Resolve-Path -LiteralPath $test).Path
    if ($actual -eq $test -and (Split-Path -Leaf $actual) -eq "Focus-setup-test-$testId" -and
        (Split-Path -Parent $actual) -eq (Resolve-Path -LiteralPath $TempRoot).Path.TrimEnd('\')) {
        Remove-Item -LiteralPath $actual -Recurse -Force
    } else { throw "Refusing to clean an unexpected path: $actual" }
}

