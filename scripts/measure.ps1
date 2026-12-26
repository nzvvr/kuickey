# Compare idle launchers one at a time. Never record search text or window titles.
[CmdletBinding()]
param(
    [ValidateSet('kuickey','Flow.Launcher')]
    [string]$ProcessName = 'kuickey',
    [ValidateRange(5,3600)]
    [int]$Seconds = 60,
    [double]$BaselineMiB = 0
)
$ErrorActionPreference = 'Stop'
$processes = @(Get-Process -Name $ProcessName)
if ($processes.Count -ne 1) { throw "Expected one running $ProcessName process" }
$process = $processes[0]
$clock = [Diagnostics.Stopwatch]::StartNew()
$start = $process.TotalProcessorTime
$samples = @(
    for ($i = 0; $i -lt $Seconds; $i++) {
        $counter = Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
        if ($null -eq $counter.WorkingSetPrivate) { throw 'Private working set unavailable' }
        $counter.WorkingSetPrivate / 1MB
        Start-Sleep -Seconds 1
    }
)
$process.Refresh()
$cpu = ($process.TotalProcessorTime - $start).TotalSeconds
$clock.Stop()
$ram = ($samples | Measure-Object -Average).Average
$report = [ordered]@{
    Process = $ProcessName
    Samples = $samples.Count
    PrivateWorkingSetMiB = [math]::Round($ram,2)
    MachineCpuPercent = [math]::Round(100 * $cpu / $clock.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 4)
}
if ($BaselineMiB -gt 0) {
    $report['MemorySavingPercent'] = [math]::Round(100 * (1 - $ram / $BaselineMiB), 2)
}
$timings = Join-Path $env:LOCALAPPDATA 'Kuickey/timings.csv'
if ($ProcessName -eq 'kuickey' -and (Test-Path -LiteralPath $timings)) {
    $rows = Import-Csv -LiteralPath $timings -Header Action,Microseconds
    foreach ($action in @('open','search','startup','apps','files')) {
        $values = @($rows | Where-Object { $_.Action -eq $action } |
            ForEach-Object { [double]$_.Microseconds / 1000 } | Sort-Object)
        if ($values.Count -gt 0) {
            $report["${action}Samples"] = $values.Count
            $report["${action}P95ms"] = [math]::Round($values[[math]::Ceiling(0.95 * $values.Count) - 1], 2)
        }
    }
}
[pscustomobject]$report
