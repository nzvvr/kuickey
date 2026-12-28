# Run from the repository root after packaging.
param(
    [string]$Zip = 'dist/shortcnt-windows-x64.zip',
    [string]$Binary = 'target/x86_64-pc-windows-msvc/release/shortcnt.exe'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$expected = @{
    'shortcnt.exe' = $Binary
    'measure.ps1' = 'scripts/measure.ps1'
    'Geist-OFL.txt' = 'assets/fonts/Geist-OFL.txt'
}
foreach ($path in @('LICENSE', 'README.md', 'CONTRIBUTING.md', 'CHANGELOG.md', 'docs/guia.md')) {
    $expected[$path] = $path
}
foreach ($file in Get-ChildItem -LiteralPath 'assets/papirus' -File) {
    $expected["papirus/$($file.Name)"] = $file.FullName
}
foreach ($theme in 'dark', 'light') {
    foreach ($logo in "shortcnt-mono-$theme.svg", "shortcnt-keycap-mono-$theme.svg") {
        $expected["assets/brand/$logo"] = "assets/brand/$logo"
    }
}

$archive = [IO.Compression.ZipFile]::OpenRead((Get-Item -LiteralPath $Zip).FullName)
try {
    foreach ($entry in $archive.Entries) {
        if (!$entry.Name) { continue }
        $path = $entry.FullName.Replace('\', '/')
        if (!$expected.ContainsKey($path)) { throw "Unexpected or duplicate ZIP entry $path" }
        $stream = $entry.Open()
        try {
            $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
        } finally {
            $stream.Dispose()
        }
        if ($actual -ne (Get-FileHash -LiteralPath $expected[$path] -Algorithm SHA256).Hash) {
            throw "ZIP content differs from source for $path"
        }
        $expected.Remove($path)
    }
    if ($expected.Count) { throw "Missing ZIP entries $($expected.Keys -join ', ')" }
} finally {
    $archive.Dispose()
}
