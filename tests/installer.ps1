# Run from the repository root on a disposable Windows runner.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Invoke-Setup($path) {
    $process = Start-Process -FilePath $path -ArgumentList '/S' -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "$path exited with $($process.ExitCode)" }
}

$setup = 'dist\shortcnt-windows-x64-setup.exe'
$dir = "$env:LOCALAPPDATA\Programs\Shortcnt"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Shortcnt.lnk'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Shortcnt'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$data = "$env:LOCALAPPDATA\Shortcnt"
$oldDir = "$env:LOCALAPPDATA\Programs\Kuickey"
$oldKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kuickey'
$oldShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Kuickey.lnk'

# A local test must never overwrite an existing launcher or its registration.
foreach ($item in @($dir, $data, $shortcut, $uninstall, $oldDir, $oldShortcut, $oldKey)) {
    if (Test-Path -LiteralPath $item) { throw "Use a clean Windows profile. Found $item" }
}
if (Test-Path $run) {
    $entries = (Get-Item $run).GetValueNames()
    if ($entries -contains 'Shortcnt' -or $entries -contains 'Kuickey') {
        throw 'Use a clean Windows profile. A startup entry already exists.'
    }
}

Invoke-Setup $setup
if (!(Test-Path "$dir\shortcnt.exe")) { throw 'Missing executable after clean install' }
$customIcon = "$dir\papirus\custom.svg"
Set-Content -LiteralPath $customIcon -Value '<svg/>'
Invoke-Setup "$dir\Uninstall.exe"
if ((Get-Content -LiteralPath $customIcon) -cne '<svg/>') { throw 'Custom icon changed' }
if (Test-Path "$dir\papirus\whatsapp.svg") { throw 'Bundled icon left after uninstall' }
Remove-Item -LiteralPath $customIcon

New-Item -ItemType Directory -Path $data | Out-Null
Set-Content "$data\config.toml" 'start_at_login = true'

# Reproduce the previous per-user installer registration on this runner.
New-Item -ItemType Directory -Path $oldDir | Out-Null
New-Item -ItemType File -Path "$oldDir\kuickey.exe", "$oldDir\Uninstall.exe", $oldShortcut | Out-Null
New-Item $oldKey | Out-Null
Set-ItemProperty $oldKey -Name InstallLocation -Value $oldDir
Set-ItemProperty $oldKey -Name UninstallString -Value ('"{0}\Uninstall.exe"' -f $oldDir)
if (!(Test-Path $run)) { New-Item $run | Out-Null }
Set-ItemProperty $run -Name Kuickey -Value ('"{0}\kuickey.exe" --background' -f $oldDir)
Invoke-Setup $setup
foreach ($item in @($oldDir, $oldShortcut, $oldKey)) {
    if (Test-Path $item) { throw "Left over after upgrade: $item" }
}
if ((Get-Item $run).GetValue('Kuickey')) { throw 'Old login entry remains' }
$command = '"{0}\shortcnt.exe" --background' -f $dir
if ((Get-ItemPropertyValue $run Shortcnt) -ne $command) { throw 'Login entry not migrated' }
Invoke-Setup $setup
foreach ($item in @("$dir\shortcnt.exe", "$dir\papirus\whatsapp.svg", "$dir\papirus\LICENSE", "$dir\papirus\NOTICE", $shortcut, $uninstall)) {
    if (!(Test-Path $item)) { throw "Missing after installation: $item" }
}
if ((Get-ItemPropertyValue $run Shortcnt) -ne $command) { throw 'Login entry changed' }
if ((Get-ItemPropertyValue $uninstall DisplayName) -cne 'Shortcnt') { throw 'Wrong application name' }
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
if ($link.TargetPath -ne "$dir\shortcnt.exe") { throw 'Wrong shortcut target' }
Invoke-Setup "$dir\Uninstall.exe"
foreach ($item in @($dir, $shortcut, $uninstall)) {
    if (Test-Path $item) { throw "Left over after uninstall: $item" }
}
if ((Get-Item $run).GetValue('Shortcnt')) { throw 'Login entry remains' }
if ((Get-Content "$data\config.toml") -ne 'start_at_login = true') { throw 'Settings changed' }
