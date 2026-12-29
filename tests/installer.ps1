# Run from the repository root on a disposable Windows runner.
param([string]$PreviousZip)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Invoke-Setup($path, [switch]$ExpectFailure) {
    $process = Start-Process -FilePath $path -ArgumentList '/S' -PassThru -Wait
    if (($process.ExitCode -ne 0) -ne $ExpectFailure.IsPresent) { throw "$path exited with $($process.ExitCode)" }
}

function Assert-InstalledLauncher {
    $app = Get-Item -LiteralPath "$dir\shortcnt.exe"
    if ($app.VersionInfo.ProductVersion -cne $target -or
        (Get-ItemPropertyValue $uninstall DisplayVersion) -cne $target -or
        (Get-ItemPropertyValue $uninstall InstallLocation) -ne $dir -or
        (Get-FileHash -LiteralPath $app.FullName -Algorithm SHA256).Hash -ne $expectedHash) {
        throw "Installed launcher does not match the tested executable for $target"
    }
}

function Set-PreviousLauncher([string]$Zip, [string]$Destination) {
    # The alpha.4 binary is only test data. Never run it or its installer.
    $expected = 'b5b1c9622080ea961e569c5296a9ca8c8fc1221de8707dd4605537cb623af1d3'
    if ((Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash -ne $expected) {
        throw 'Unexpected alpha.4 archive'
    }
    $archive = [IO.Compression.ZipFile]::OpenRead((Get-Item -LiteralPath $Zip).FullName)
    try {
        [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry('shortcnt.exe'), $Destination, $true)
    } finally {
        $archive.Dispose()
    }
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
    public static extern uint GetClassLongW(IntPtr hwnd, int index);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDlgItem(IntPtr hwnd, int id);
    [DllImport("user32.dll")]
    public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, UIntPtr w,
        StringBuilder text, uint flags, uint timeout, out UIntPtr result);
}
'@

function Test-Ocaso(
    [string[]]$Expected = @('Instalar Shortcnt', 'Install Shortcnt'),
    [switch]$Cancel,
    [switch]$Blocked,
    [switch]$RetryAfterQuit
) {
    $process = Start-Process -FilePath $setup -PassThru
    $running = $null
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
            # The layered bitmap already includes a rounded shadow. A second
            # CS_DROPSHADOW on the window class would be rectangular.
            if (([OcasoTest]::GetClassLongW($window, -26) -band 0x20000) -ne 0) {
                throw 'Unexpected system shadow on Ocaso'
            }
            $button = [OcasoTest]::GetDlgItem($window, 12)
            $count = [UIntPtr]::Zero
            # WM_GETTEXT reads the accessible label of the primary button.
            $result = [OcasoTest]::SendMessageTimeout($button, 13, [UIntPtr]128, $text, 2, 1000, [ref]$count)
            if ($result -eq [IntPtr]::Zero -or $count -eq [UIntPtr]::Zero) { continue }
            if (!$clicked -and $text.ToString() -cin $Expected) {
                if ($Cancel) { break }
                if ($RetryAfterQuit -and !$running) {
                    $running = [Threading.Mutex]::new($false, 'Local\Shortcnt.Launcher')
                }
                # BM_CLICK starts installation without opening the launcher at the end.
                $clicked = [OcasoTest]::PostMessageW($button, 245, [IntPtr]::Zero, [IntPtr]::Zero)
                if ($Blocked -and $clicked) { break }
            } elseif ($clicked -and $running -and $text.ToString() -ceq 'Reintentar') {
                Assert-PreviousLauncher
                $running.Dispose()
                $running = $null
                # The mutex can disappear before Windows releases the image.
                $image = [IO.File]::Open("$dir\shortcnt.exe", 'Open', 'Read', 'Read')
                try {
                    if (![OcasoTest]::PostMessageW($button, 245, [IntPtr]::Zero, [IntPtr]::Zero)) {
                        throw 'Could not retry the upgrade'
                    }
                    Start-Sleep -Milliseconds 1800
                } finally {
                    $image.Dispose()
                }
            } elseif ($clicked -and $text.ToString() -cin 'Abrir Shortcnt', 'Open Shortcnt') {
                if ($running) { throw 'Setup reported success while Shortcnt was running' }
                break
            }
        }
        if ([datetime]::UtcNow -ge $deadline) { throw "Ocaso timed out at '$text'" }
        if (!$Blocked -and !$process.CloseMainWindow()) { throw 'Ocaso refused to close' }
        if (!$process.WaitForExit(10000)) { throw 'Ocaso did not close' }
        if ($process.ExitCode -ne [int]($Cancel -or $Blocked)) { throw "Ocaso exited with $($process.ExitCode)" }
    } finally {
        if ($running) { $running.Dispose() }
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

$output = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$binary = Join-Path $output 'x86_64-pc-windows-msvc/release/shortcnt.exe'
$target = (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion
$expectedHash = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
if (!$target -or (Get-Item -LiteralPath $setup).VersionInfo.ProductVersion -cne $target) {
    throw 'Launcher and installer versions differ'
}
Test-Ocaso -Cancel
foreach ($item in @($dir, $shortcut, $uninstall)) {
    if (Test-Path -LiteralPath $item) { throw "Cancellation left $item" }
}
Test-Ocaso
if ((Get-FileHash "$dir\Geist-OFL.txt").Hash -ne (Get-FileHash 'assets\fonts\Geist-OFL.txt').Hash) { throw 'Missing or incorrect Geist license' }
if ((Get-ItemPropertyValue $uninstall InstallerLanguage) -notin '1033', '1034') { throw 'Missing installer language' }
Assert-InstalledLauncher

& "$PSScriptRoot/agent-placement.ps1" -Launcher "$dir\shortcnt.exe"

# Exercise each decision through the same per-user registration as an actual upgrade.
Set-ItemProperty $uninstall -Name InstallerLanguage -Value '1034'
Test-Ocaso -Expected 'Reinstalar Shortcnt'
Assert-InstalledLauncher
if ($PreviousZip) {
    Set-PreviousLauncher $PreviousZip "$dir\shortcnt.exe"
    Set-ItemProperty $uninstall -Name DisplayVersion -Value '0.1.0-alpha.4'
} else {
    # Recreate the real per-user install, including alpha.4's uninstaller,
    # registry keys, licenses and shortcut. Never run the old launcher.
    Invoke-Setup "$dir\Uninstall.exe"
    $fixture = Join-Path ([IO.Directory]::CreateTempSubdirectory().FullName) 'alpha4-setup.exe'
    try {
        Invoke-WebRequest -Uri 'https://github.com/nzvvr/shortcnt/releases/download/v0.1.0-alpha.4/shortcnt-windows-x64-setup.exe' -OutFile $fixture -MaximumRetryCount 2
        if ((Get-FileHash $fixture).Hash -ne 'd012cab30f465e56c7aeb306986057c7e18076a15829d6cdd73978b4958c45a5') {
            throw 'Unexpected alpha.4 installer'
        }
        Invoke-Setup $fixture
        Set-ItemProperty $uninstall -Name InstallerLanguage -Value '1034'
    } finally {
        if (Test-Path $fixture) { Remove-Item -LiteralPath $fixture }
        Remove-Item -LiteralPath (Split-Path $fixture)
    }
}
$previous = (Get-Item "$dir\shortcnt.exe").VersionInfo.ProductVersion
if ($previous -cne '0.1.0-alpha.4') { throw 'Missing previous launcher' }
$previousHash = (Get-FileHash "$dir\shortcnt.exe").Hash
$profileFiles = @('config.toml', 'preferences.toml', 'agents.json')
foreach ($file in $profileFiles) { Set-Content -LiteralPath "$data\$file" -Value 'unchanged' }

function Assert-PreviousLauncher {
    if ((Get-FileHash "$dir\shortcnt.exe").Hash -ne $previousHash -or
        (Get-ItemPropertyValue $uninstall DisplayVersion) -cne $previous) {
        throw 'Blocked upgrade modified the installed version'
    }
}

# A running launcher or a file lock that prevents replacement must block setup.
$guard = [Threading.Mutex]::new($false, 'Local\Shortcnt.Launcher')
try { Invoke-Setup $setup -ExpectFailure } finally { $guard.Dispose() }
Assert-PreviousLauncher
$lock = [IO.File]::Open("$dir\shortcnt.exe", 'Open', 'Read', 'Read')
try { Invoke-Setup $setup -ExpectFailure } finally { $lock.Dispose() }
Assert-PreviousLauncher
if (!(Select-String -Path "$data\update.log" -Pattern 'backup-launcher win32=(5|32|33|1224) ' -Quiet)) {
    throw 'Missing diagnostic for a locked launcher'
}
if (Get-ChildItem $dir -Filter '.update-*' -Force) { throw 'Rollback left a workspace' }
# Fail after the file swap, while NSIS is writing the Start menu entry.
$linkLock = [IO.File]::Open($shortcut, 'Open', 'Read', 'Read')
try { Invoke-Setup $setup -ExpectFailure } finally { $linkLock.Dispose() }
Assert-PreviousLauncher
if (!(Select-String -Path "$data\update.log" -Pattern 'restored win32=0' -Quiet)) {
    throw 'Setup did not roll back after registration failed'
}
Test-Ocaso -Expected 'Actualizar Shortcnt' -RetryAfterQuit
Assert-InstalledLauncher
foreach ($file in $profileFiles) {
    if ((Get-Content -LiteralPath "$data\$file") -cne 'unchanged') { throw "Changed profile file $file" }
}
if (Get-ChildItem $dir -Filter '.update-*' -Force) { throw 'Commit left a workspace' }

# The in-app updater must wait for the old process and respect update-on-exit.
$waiter = Start-Process pwsh -ArgumentList '-NoProfile -NonInteractive -Command Start-Sleep -Seconds 4' -PassThru
$updater = Start-Process $setup -ArgumentList "/S /SHORTCNT-PID=$($waiter.Id) /SHORTCNT-RESTART=0" -PassThru
if ($updater.WaitForExit(1500)) { throw 'Update did not wait for the launcher' }
if (!$waiter.WaitForExit(12000) -or !$updater.WaitForExit(30000) -or $updater.ExitCode -ne 0) {
    throw 'Deferred update did not complete'
}
if (Get-Process shortcnt -ErrorAction SilentlyContinue) { throw 'Update-on-exit opened Shortcnt' }
Assert-InstalledLauncher
Set-ItemProperty $uninstall -Name InstallerLanguage -Value '1033'
Test-Ocaso -Expected 'Reinstall Shortcnt' -Cancel
Set-ItemProperty $uninstall -Name DisplayVersion -Value '0.0.1'
Test-Ocaso -Expected 'Update Shortcnt' -Cancel
if ((Get-ItemPropertyValue $uninstall DisplayVersion) -cne '0.0.1') { throw 'Cancel changed the version' }

Set-ItemProperty $uninstall -Name DisplayVersion -Value '999.0.0'
$before = (Get-Item "$dir\shortcnt.exe").LastWriteTimeUtc
Test-Ocaso -Expected 'Close' -Blocked
Invoke-Setup $setup -ExpectFailure
if ((Get-ItemPropertyValue $uninstall DisplayVersion) -cne '999.0.0' -or
    (Get-Item "$dir\shortcnt.exe").LastWriteTimeUtc -ne $before) { throw 'Downgrade modified the installation' }
Set-ItemProperty $uninstall -Name InstallerLanguage -Value '1034'
Remove-ItemProperty $uninstall -Name DisplayVersion
Test-Ocaso -Expected 'Cerrar' -Blocked
Invoke-Setup $setup -ExpectFailure
Set-ItemProperty $uninstall -Name DisplayVersion -Value $target
Invoke-Setup "$dir\Uninstall.exe"
Invoke-Setup $setup
Assert-InstalledLauncher
$customIcon = "$dir\papirus\custom.svg"
Set-Content -LiteralPath $customIcon -Value '<svg/>'
Invoke-Setup "$dir\Uninstall.exe"
if ((Get-Content -LiteralPath $customIcon) -cne '<svg/>') { throw 'Custom icon changed' }
if (Test-Path "$dir\papirus\whatsapp.svg") { throw 'Bundled icon left after uninstall' }
Remove-Item -LiteralPath $customIcon

New-Item -ItemType Directory -Path $data -Force | Out-Null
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
