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
    $binary = Join-Path $output "$target/release/shortcnt.exe"
    $exe = Get-Item -LiteralPath $binary
    $info = $exe.VersionInfo
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read workspace version' }
    $launcher = $metadata.packages | Where-Object name -eq 'shortcnt'
    if (!$launcher.version -or $info.ProductVersion -cne $launcher.version) {
        throw "Launcher version $($info.ProductVersion) does not match Cargo version $($launcher.version)"
    }
    if ($info.ProductName -cne 'Shortcnt' -or $info.OriginalFilename -cne 'shortcnt.exe') {
        throw 'Missing Shortcnt version resources'
    }
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    $zip = 'dist/shortcnt-windows-x64.zip'
    $files = @(
        $binary, 'LICENSE', 'README.md', 'CONTRIBUTING.md', 'CHANGELOG.md',
        'scripts/measure.ps1', 'assets/papirus', 'assets/fonts/Geist-OFL.txt'
    )
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
    # Preserve the README links without packaging development notes from docs/.
    $archive = [IO.Compression.ZipFile]::Open((Get-Item $zip).FullName, 'Update')
    try {
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $archive, (Get-Item -LiteralPath 'docs/guia.md').FullName, 'docs/guia.md'
        ) | Out-Null
        foreach ($logo in Get-ChildItem -Path 'assets/brand/shortcnt-*mono-*.svg') {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, $logo.FullName, "assets/brand/$($logo.Name)"
            ) | Out-Null
        }
    } finally {
        $archive.Dispose()
    }
    Get-FileHash -LiteralPath $zip -Algorithm SHA256

    if ($Installer) {
        $compiler = Get-Command makensis.exe -CommandType Application -ErrorAction SilentlyContinue
        $makensis = if ($compiler) { $compiler.Source } else { "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
        if (!(Test-Path -LiteralPath $makensis -PathType Leaf)) {
            throw 'Install NSIS 3.10 or newer to build the installer. The portable ZIP is ready.'
        }
        # NSIS loads x86 plug-ins in-process. The launcher itself remains x64.
        $pluginTarget = 'i686-pc-windows-msvc'
        cargo rustc --locked --release -p ocaso --target $pluginTarget -- -C target-feature=+crt-static
        if ($LASTEXITCODE -ne 0) {
            throw 'Ocaso build failed. Check the x86 MSVC tools and run rustup target add i686-pc-windows-msvc.'
        }
        $plugin = Get-Item -LiteralPath (Join-Path $output "$pluginTarget/release/ocaso.dll")
        $version = $info.ProductVersion
        $fileVersion = $info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart, $info.FilePrivatePart -join '.'
        $source = $exe.FullName
        $digest = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
        # Remove only files shipped by Shortcnt, even if the user added other SVGs.
        $cleanup = Join-Path $exe.DirectoryName 'papirus-uninstall.nsh'
        Get-ChildItem -LiteralPath 'assets/papirus' -File | ForEach-Object {
            'Delete "$INSTDIR\papirus\{0}"' -f $_.Name
        } | Set-Content -LiteralPath $cleanup -Encoding utf8
        & $makensis /V2 /WX /INPUTCHARSET UTF8 "/DAPP_VERSION=$version" "/DFILE_VERSION=$fileVersion" "/DAPP_BINARY=$source" "/DAPP_SHA256=$digest" "/DOCASO_DIR=$($plugin.DirectoryName)" "/DPAPIRUS_UNINSTALL=$cleanup" scripts/installer.nsi
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
        Get-FileHash -LiteralPath 'dist/shortcnt-windows-x64-setup.exe' -Algorithm SHA256
    }
} finally {
    Pop-Location
}
