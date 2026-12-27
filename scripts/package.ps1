# Run from a Windows developer shell. Add -Installer to also build the setup EXE.
param([switch]$Installer)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $target = 'x86_64-pc-windows-msvc'
    cargo build --locked --release --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Windows release build failed' }
    $output = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $binary = Join-Path $output "$target/release/kuickey.exe"
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    $zip = 'dist/kuickey-windows-x64.zip'
    $files = @($binary, 'LICENSE', 'README.md', 'docs', 'scripts/measure.ps1')
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
    Get-FileHash -LiteralPath $zip -Algorithm SHA256

    if ($Installer) {
        $compiler = Get-Command makensis.exe -CommandType Application -ErrorAction SilentlyContinue
        $makensis = if ($compiler) { $compiler.Source } else { "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
        if (!(Test-Path -LiteralPath $makensis -PathType Leaf)) {
            throw 'Install NSIS 3.10 or newer to build the installer. The portable ZIP is ready.'
        }
        $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0) { throw 'Could not read the package version' }
        $version = $metadata.packages[0].version
        # Windows version resources require four numbers, even for a prerelease.
        $revision = 65535
        if ($version -match '-(alpha|beta|rc)\.(\d+)$') {
            $number = [int]$Matches[2]
            if ($number -gt 9999) { throw 'Prerelease number exceeds 9999' }
            $revision = @{ alpha = 0; beta = 10000; rc = 20000 }[$Matches[1]] + $number
        }
        $fileVersion = ($version -split '[-+]')[0] + ".$revision"
        $source = (Get-Item -LiteralPath $binary).FullName
        & $makensis /V2 /WX /INPUTCHARSET UTF8 "/DAPP_VERSION=$version" "/DFILE_VERSION=$fileVersion" "/DAPP_BINARY=$source" scripts/installer.nsi
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
        Get-FileHash -LiteralPath 'dist/kuickey-windows-x64-setup.exe' -Algorithm SHA256
    }
} finally {
    Pop-Location
}
