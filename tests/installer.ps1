# Run from the repository root on a disposable Windows runner.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Invoke-Setup($path) {
    $process = Start-Process -FilePath $path -ArgumentList '/S' -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "$path exited with $($process.ExitCode)" }
}

# Exercise the packaged plug-in without desktop coordinates or simulated keystrokes.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class OcasoTest {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int size);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDlgItem(IntPtr hwnd, int id);
    [DllImport("user32.dll")]
    public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, UIntPtr w,
        StringBuilder text, uint flags, uint timeout, out UIntPtr result);
}
'@

function Test-Ocaso([switch]$Cancel) {
    $process = Start-Process -FilePath $setup -PassThru
    try {
        $deadline = [datetime]::UtcNow.AddSeconds(45)
        $clicked = $false
        $text = [Text.StringBuilder]::new(128)
        while ([datetime]::UtcNow -lt $deadline) {
            Start-Sleep -Milliseconds 150
            $process.Refresh()
            if ($process.HasExited) { throw 'Installer quit before the window was closed' }
            $window = $process.MainWindowHandle
            if ($window -eq [IntPtr]::Zero) { continue }
            [void][OcasoTest]::GetClassName($window, $text, $text.Capacity)
            if ($text.ToString() -cne 'Shortcnt.Ocaso') { continue }
            $button = [OcasoTest]::GetDlgItem($window, 12)
            $count = [UIntPtr]::Zero
            # WM_GETTEXT reads the accessible label of the primary button.
            $result = [OcasoTest]::SendMessageTimeout($button, 13, [UIntPtr]128, $text, 2, 1000, [ref]$count)
            if ($result -eq [IntPtr]::Zero -or $count -eq [UIntPtr]::Zero) { continue }
            if (!$clicked -and $text.ToString() -cin 'Instalar Shortcnt', 'Install Shortcnt') {
                if ($Cancel) { break }
                # BM_CLICK starts installation without opening the launcher at the end.
                $clicked = [OcasoTest]::PostMessageW($button, 245, [IntPtr]::Zero, [IntPtr]::Zero)
            } elseif ($clicked -and $text.ToString() -cin 'Abrir Shortcnt', 'Open Shortcnt') {
                break
            }
        }
        if ([datetime]::UtcNow -ge $deadline) { throw "Ocaso timed out at '$text'" }
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(10000)) { throw 'Ocaso did not close' }
        if ($process.ExitCode -ne [int]$Cancel.IsPresent) { throw "Ocaso exited with $($process.ExitCode)" }
    } finally {
        if (!$process.HasExited) { $process.Kill() }
        $process.Dispose()
    }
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

Test-Ocaso -Cancel
foreach ($item in @($dir, $shortcut, $uninstall)) {
    if (Test-Path -LiteralPath $item) { throw "Cancellation left $item" }
}
Test-Ocaso
if ((Get-ItemPropertyValue $uninstall InstallerLanguage) -notin '1033', '1034') { throw 'Missing installer language' }
Invoke-Setup "$dir\Uninstall.exe"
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
# Simulate an earlier interactive installation in Spanish.
Set-ItemProperty $uninstall -Name InstallerLanguage -Value '1034'
Invoke-Setup $setup
if ((Get-ItemPropertyValue $uninstall InstallerLanguage) -ne '1034') { throw 'Silent upgrade changed installer language' }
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
