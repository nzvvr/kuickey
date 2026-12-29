# Exercise the installed app on the disposable Windows runner, with no Codex
# on PATH and a separate profile. Send input only to this test's own HWND.
param([Parameter(Mandatory)][string]$Launcher)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class PanelTest {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern int GetWindowRgnBox(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
}
'@

# The HWND for Agents fills the work area vertically. Its clipped region
# should still be centered and flush with the bottom, including the 8px inset.
function Wait-Panel([bool]$Agents) {
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    $client = [PanelTest+Rect]::new()
    $box = [PanelTest+Rect]::new()
    do {
        Start-Sleep -Milliseconds 100
        $app.Refresh()
        if ($app.HasExited) { throw "Launcher exited with $($app.ExitCode)" }
        $hwnd = $app.MainWindowHandle
        if ($hwnd -eq [IntPtr]::Zero -or ![PanelTest]::GetClientRect($hwnd, [ref]$client)) { continue }
        if ([PanelTest]::GetWindowRgnBox($hwnd, [ref]$box) -lt 2) { continue }
        $centerError = [Math]::Abs($box.Left + $box.Right - $client.Right)
        $bottomError = [Math]::Abs($box.Bottom - $client.Bottom)
        $isAgentPanel = $client.Bottom -gt (480 * [PanelTest]::GetDpiForWindow($hwnd) / 96)
        if ($isAgentPanel -eq $Agents -and $centerError -le 2 -and $bottomError -le 1) {
            Write-Host "Agents=$Agents viewport=$($client.Right)x$($client.Bottom) region=$($box.Left),$($box.Top),$($box.Right),$($box.Bottom)"
            return $hwnd
        }
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Agents=$Agents viewport=$($client.Right)x$($client.Bottom) region=$($box.Left),$($box.Top),$($box.Right),$($box.Bottom)"
}

$root = [IO.Directory]::CreateTempSubdirectory()
$start = [Diagnostics.ProcessStartInfo]::new($Launcher)
$start.UseShellExecute = $false
$start.Environment['LOCALAPPDATA'] = $root.FullName
$start.Environment['PATH'] = "$env:SystemRoot\System32"
$dir = $root.CreateSubdirectory('Shortcnt').FullName
Set-Content "$dir\config.toml" -Value 'hotkey = ""', 'language = "es"'
$app = [Diagnostics.Process]::Start($start)
try {
    $hwnd = Wait-Panel $false
    $size = [PanelTest+Rect]::new()
    [void][PanelTest]::GetClientRect($hwnd, [ref]$size)
    $scale = [PanelTest]::GetDpiForWindow($hwnd) / 96
    # Agents is immediately left of Settings, in the 64px search bar.
    $x = $size.Right - [int](100 * $scale)
    $y = $size.Bottom - [int](32 * $scale)
    $point = [IntPtr](($y -shl 16) -bor $x)
    [void][PanelTest]::PostMessageW($hwnd, 0x200, [IntPtr]0, $point)
    [void][PanelTest]::PostMessageW($hwnd, 0x201, [IntPtr]1, $point)
    [void][PanelTest]::PostMessageW($hwnd, 0x202, [IntPtr]0, $point)
    $hwnd = Wait-Panel $true
    # Exercise both WM_HOTKEY routes without registering global keys.
    [void][PanelTest]::PostMessageW($hwnd, 0x312, [IntPtr]1, [IntPtr]::Zero)
    $hwnd = Wait-Panel $false
    [void][PanelTest]::PostMessageW($hwnd, 0x312, [IntPtr]3, [IntPtr]::Zero)
    [void](Wait-Panel $true)
} finally {
    if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
    $app.Dispose()
    $root.Delete($true)
}
