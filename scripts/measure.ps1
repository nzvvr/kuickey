# Compare idle launchers one at a time. Never record search text or window titles.
[CmdletBinding()]
param(
    [ValidateSet('shortcnt','Flow.Launcher')]
    [string]$ProcessName = 'shortcnt',
    [ValidateRange(5,86400)]
    [int]$Seconds = 60,
    [ValidateRange(1,300)]
    [int]$IntervalSeconds = 1,
    [string]$SampleCsv,
    [double]$BaselineMiB = 0
)
$ErrorActionPreference = 'Stop'
$processes = @(Get-Process -Name $ProcessName)
if ($processes.Count -ne 1) { throw "Expected one running $ProcessName process" }
$process = $processes[0]
if ($SampleCsv -and (Test-Path -LiteralPath $SampleCsv)) { throw 'Choose a new sample file' }
$clock = [Diagnostics.Stopwatch]::StartNew()
$start = $process.TotalProcessorTime
$samples = @(
    for ($i = 0; $i -lt $Seconds; $i += $IntervalSeconds) {
        if ($process.HasExited) { throw "$ProcessName stopped during measurement" }
        $counter = Get-CimInstance -ClassName Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
        if ($null -eq $counter.WorkingSetPrivate) { throw 'Private working set unavailable' }
        $value = $counter.WorkingSetPrivate / 1MB
        if ($SampleCsv) {
            [pscustomobject]@{
                ElapsedSeconds = [math]::Round($clock.Elapsed.TotalSeconds, 2)
                PrivateWorkingSetMiB = [math]::Round($value, 2)
                PrivateBytesMiB = [math]::Round($counter.PrivateBytes / 1MB, 2)
            } | Export-Csv -LiteralPath $SampleCsv -Append -NoTypeInformation
        }
        $value
        $wait = [math]::Min($Seconds, $i + $IntervalSeconds) - $clock.Elapsed.TotalSeconds
        if ($wait -gt 0) { Start-Sleep -Milliseconds ([math]::Ceiling($wait * 1000)) }
    }
)
$process.Refresh()
if ($process.HasExited) { throw "$ProcessName stopped during measurement" }
$cpu = ($process.TotalProcessorTime - $start).TotalSeconds
$clock.Stop()
$ram = ($samples | Measure-Object -Average).Average
$report = [ordered]@{
    Process = $ProcessName
    Samples = $samples.Count
    ElapsedSeconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
    FirstMiB = [math]::Round($samples[0], 2)
    LastMiB = [math]::Round($samples[-1], 2)
    PeakMiB = [math]::Round(($samples | Measure-Object -Maximum).Maximum, 2)
    PrivateWorkingSetMiB = [math]::Round($ram,2)
    MachineCpuPercent = [math]::Round(100 * $cpu / $clock.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 4)
}
if ($BaselineMiB -gt 0) {
    $report['MemorySavingPercent'] = [math]::Round(100 * (1 - $ram / $BaselineMiB), 2)
}
$timings = Join-Path $env:LOCALAPPDATA 'Shortcnt/timings.csv'
if ($ProcessName -eq 'shortcnt' -and (Test-Path -LiteralPath $timings)) {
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
