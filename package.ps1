# Run from a PowerShell session with Rust for x86_64 Windows installed.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $hostTarget = (rustc -vV | Select-String '^host: ').Line.Substring(6)
    if ($hostTarget -notin @('x86_64-pc-windows-msvc','x86_64-pc-windows-gnu')) {
        throw "Only Windows x64 is packaged by this script. Current host is $hostTarget."
    }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
    $out = Join-Path $PSScriptRoot 'dist'
    $release = Join-Path $target 'release'
    if ($hostTarget -eq 'x86_64-pc-windows-gnu') {
        $previousLld = $env:FOCUS_LLD
        try {
            $env:FOCUS_LLD = '1'
            foreach ($binary in @('focus', 'focus-query')) {
                cargo rustc --locked --release --bin $binary -- -C linker=rust-lld.exe -C linker-flavor=ld.lld -C link-self-contained=yes
                if ($LASTEXITCODE -ne 0) { throw "Build failed for $binary." }
            }
        } finally {
            $env:FOCUS_LLD = $previousLld
        }
    } else {
        cargo build --locked --release
    }
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    if ($hostTarget -eq 'x86_64-pc-windows-gnu') {
        $loader = Get-ChildItem -LiteralPath (Join-Path $release 'build') -Recurse -File -Filter 'WebView2Loader.dll' |
            Where-Object { $_.Directory.Name -eq 'x64' -and $_.FullName -match 'webview2-com-sys' } |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if (-not $loader) { throw 'Missing x64 WebView2Loader.dll.' }
        Copy-Item -LiteralPath $loader.FullName -Destination $out -Force
    }
    Copy-Item -LiteralPath (Join-Path $release 'focus.exe') -Destination (Join-Path $out 'Focus.exe') -Force
    Copy-Item -LiteralPath (Join-Path $release 'focus-query.exe') -Destination $out -Force
    Copy-Item -LiteralPath 'THIRD-PARTY-NOTICES.txt' -Destination $out -Force
    Write-Output "Ready: $out\Focus.exe"
} finally {
    Pop-Location
}
