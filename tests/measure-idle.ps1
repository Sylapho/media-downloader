param(
    [string]$Executable = (Join-Path $PSScriptRoot '..\src-tauri\target\release\media-downloader.exe'),
    [ValidateRange(1, 600)][int]$WarmupSeconds = 10,
    [ValidateRange(1, 600)][int]$SampleSeconds = 30
)
$ErrorActionPreference = 'Stop'

# Manual measurement of an idle release build: memory and average CPU of the
# application and every process it spawned (WebView2 included). Build first with
# `pnpm tauri build --no-bundle`. Nothing is downloaded; the window stays on Home.

$path = (Resolve-Path -LiteralPath $Executable).Path

function Get-ProcessTree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = [System.Collections.Generic.List[int]]::new()
    $ids.Add($RootId)
    for ($index = 0; $index -lt $ids.Count; $index++) {
        foreach ($child in $all | Where-Object { $_.ParentProcessId -eq $ids[$index] }) {
            if (-not $ids.Contains([int]$child.ProcessId)) { $ids.Add([int]$child.ProcessId) }
        }
    }
    foreach ($id in $ids) { Get-Process -Id $id -ErrorAction SilentlyContinue }
}

function Get-CpuSeconds($Processes) {
    $total = 0.0
    foreach ($process in $Processes) {
        $process.Refresh()
        if (-not $process.HasExited) { $total += $process.TotalProcessorTime.TotalSeconds }
    }
    return $total
}

$app = Start-Process -FilePath $path -PassThru
try {
    Start-Sleep -Seconds $WarmupSeconds
    if ($app.HasExited) { throw "The application exited during warm-up (code $($app.ExitCode))." }
    $tree = @(Get-ProcessTree $app.Id)
    $before = Get-CpuSeconds $tree
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $SampleSeconds
    $after = Get-CpuSeconds $tree
    $elapsed = $clock.Elapsed.TotalSeconds
    $tree = @(Get-ProcessTree $app.Id)
    foreach ($process in $tree) { $process.Refresh() }

    $rows = $tree | Group-Object ProcessName | ForEach-Object {
        [pscustomobject]@{
            Process        = $_.Name
            Count          = $_.Count
            PrivateMiB     = [math]::Round(($_.Group | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
            WorkingSetMiB  = [math]::Round(($_.Group | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 1)
        }
    }
    $rows | Format-Table -AutoSize | Out-String | Write-Output

    $cores = [Environment]::ProcessorCount
    [pscustomobject]@{
        Executable          = $path
        Processes           = $tree.Count
        PrivateMiB          = [math]::Round(($tree | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
        WorkingSetMiB       = [math]::Round(($tree | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 1)
        # Share of the whole machine; multiply by the core count for one-core percent.
        IdleCpuPercent      = [math]::Round(100 * ($after - $before) / ($elapsed * $cores), 2)
        LogicalProcessors   = $cores
        SampleSeconds       = [math]::Round($elapsed, 1)
    } | Format-List | Out-String | Write-Output
}
finally {
    # Stop only the process tree this script started.
    foreach ($process in @(Get-ProcessTree $app.Id)) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
}
