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
    [StructLayout(LayoutKind.Sequential)]
    public struct MonitorInfo { public int Size; public Rect Monitor, Work; public uint Flags; }
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
    [DllImport("user32.dll")] public static extern bool GetMonitorInfoW(IntPtr monitor, ref MonitorInfo info);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern int GetWindowRgnBox(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
}
'@

# The HWND for Agents fills the work area vertically. Its clipped region
# should still be centered and flush with the bottom, including the 8px inset.
function Wait-Panel([bool]$Agents, [int]$Height = 0) {
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    $client = [PanelTest+Rect]::new()
    $box = [PanelTest+Rect]::new()
    $outer = [PanelTest+Rect]::new()
    $monitor = [PanelTest+MonitorInfo]::new()
    $monitor.Size = [Runtime.InteropServices.Marshal]::SizeOf($monitor)
    do {
        Start-Sleep -Milliseconds 100
        $app.Refresh()
        if ($app.HasExited) { throw "Launcher exited with $($app.ExitCode)" }
        $hwnd = $app.MainWindowHandle
        if ($hwnd -eq [IntPtr]::Zero -or ![PanelTest]::GetClientRect($hwnd, [ref]$client)) { continue }
        if ([PanelTest]::GetWindowRgnBox($hwnd, [ref]$box) -lt 2) { continue }
        if (![PanelTest]::GetWindowRect($hwnd, [ref]$outer)) { continue }
        if (![PanelTest]::GetMonitorInfoW([PanelTest]::MonitorFromWindow($hwnd, 2), [ref]$monitor)) { continue }
        $scale = [PanelTest]::GetDpiForWindow($hwnd) / 96
        # Window regions use outer coordinates, not client coordinates. Verify
        # the visible edge against the actual taskbar and monitor work area.
        $centerError = [Math]::Abs(2 * $outer.Left + $box.Left + $box.Right - $monitor.Work.Left - $monitor.Work.Right)
        $bottomInset = if ($Agents) { 0 } else { 8 * $scale }
        $bottomError = [Math]::Abs($outer.Top + $box.Bottom + $bottomInset - $monitor.Work.Bottom)
        $isAgentPanel = $client.Bottom -gt (480 * $scale + 1)
        if ($Height -and [Math]::Abs($box.Bottom - $box.Top - $Height * $scale) -gt 2) { continue }
        # Empty Agents has an extra 8px transparent inset around the same 724px card.
        $width = if ($Agents) { 740 } else { 724 }
        if ([Math]::Abs($box.Right - $box.Left - $width * $scale) -gt 2) { continue }
        if ($isAgentPanel -eq $Agents -and $centerError -le 2 -and $bottomError -le 1) {
            Write-Host "Agents=$Agents viewport=$($client.Right)x$($client.Bottom) region=$($box.Left),$($box.Top),$($box.Right),$($box.Bottom) origin=$($outer.Left),$($outer.Top) work=$($monitor.Work.Right)x$($monitor.Work.Bottom)"
            return $hwnd
        }
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Agents=$Agents viewport=$($client.Right)x$($client.Bottom) region=$($box.Left),$($box.Top),$($box.Right),$($box.Bottom) origin=$($outer.Left),$($outer.Top) work=$($monitor.Work.Right)x$($monitor.Work.Bottom)"
}

function Click-Panel([IntPtr]$Window, [int]$FromRight, [int]$FromBottom) {
    $size = [PanelTest+Rect]::new()
    [void][PanelTest]::GetClientRect($Window, [ref]$size)
    $scale = [PanelTest]::GetDpiForWindow($Window) / 96
    $x = $size.Right - [int]($FromRight * $scale)
    $y = $size.Bottom - [int]($FromBottom * $scale)
    $point = [IntPtr](($y -shl 16) -bor $x)
    [void][PanelTest]::PostMessageW($Window, 0x200, [IntPtr]0, $point)
    [void][PanelTest]::PostMessageW($Window, 0x201, [IntPtr]1, $point)
    [void][PanelTest]::PostMessageW($Window, 0x202, [IntPtr]0, $point)
}

$root = [IO.Directory]::CreateTempSubdirectory()
$start = [Diagnostics.ProcessStartInfo]::new($Launcher)
$start.UseShellExecute = $false
$start.Environment['LOCALAPPDATA'] = $root.FullName
$start.Environment['PATH'] = "$env:SystemRoot\System32"
$dir = $root.CreateSubdirectory('Shortcnt').FullName
$app = [Diagnostics.Process]::Start($start)
try {
    # A clean profile opens Settings. The third row, right below both
    # shortcuts, opens the account menu without ever starting a download.
    $hwnd = Wait-Panel $false 368
    if (Test-Path "$dir\codex") { throw 'The initial settings screen started Codex' }
    Click-Panel $hwnd 440 266
    $hwnd = Wait-Panel $false 222
    Click-Panel $hwnd 440 82 # Skip for now
    $hwnd = Wait-Panel $false 368
    if ((Test-Path "$dir\codex\runtime") -or (Test-Path "$dir\agents.json")) {
        throw 'Skipping provider setup installed Codex or created a conversation'
    }
    Click-Panel $hwnd 702 26 # Back to search
    $hwnd = Wait-Panel $false 52
    Click-Panel $hwnd 80 26 # Agents, immediately left of Settings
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
