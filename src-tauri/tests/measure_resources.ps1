<#
.SYNOPSIS
  Measures RAM (MB, including WebView2 child processes) and idle CPU% for Maestro.
.PARAMETER ExePath
  Path to maestro.exe (default: out/maestro.exe)
.PARAMETER Seconds
  Measurement duration in seconds (default: 300 = 5 minutes)
#>
param(
    [string]$ExePath = "$PSScriptRoot\..\..\out\maestro.exe",
    [int]$Seconds = 300
)

$ErrorActionPreference = "Stop"
$exe = (Resolve-Path $ExePath).Path
Write-Host "Starting $exe ..."
$proc = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 5

function Get-TreeProcesses([int]$rootPid) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $ids = New-Object System.Collections.Generic.HashSet[int]
    $queue = New-Object System.Collections.Generic.Queue[int]
    [void]$ids.Add($rootPid)
    $queue.Enqueue($rootPid)
    while ($queue.Count -gt 0) {
        $cur = $queue.Dequeue()
        foreach ($p in $all) {
            if ($p.ParentProcessId -eq $cur -and -not $ids.Contains([int]$p.ProcessId)) {
                [void]$ids.Add([int]$p.ProcessId)
                $queue.Enqueue([int]$p.ProcessId)
            }
        }
    }
    return $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ }
}

$cores = [Environment]::ProcessorCount
$startTree = Get-TreeProcesses $proc.Id
$cpuStart = @{}
foreach ($p in $startTree) { $cpuStart[$p.Id] = $p.CPU }
$t0 = Get-Date

Write-Host "Sampling for $Seconds seconds across $cores cores..."
$peakMb = 0.0
$samples = @()
while (((Get-Date) - $t0).TotalSeconds -lt $Seconds) {
    $tree = Get-TreeProcesses $proc.Id
    $mb = ($tree | Measure-Object WorkingSet64 -Sum).Sum / 1MB
    if ($mb -gt $peakMb) { $peakMb = $mb }
    $samples += $mb
    Start-Sleep -Seconds 10
}

$elapsed = ((Get-Date) - $t0).TotalSeconds
$endTree = Get-TreeProcesses $proc.Id
$cpuDelta = 0.0
foreach ($p in $endTree) {
    $prev = if ($cpuStart.ContainsKey($p.Id)) { $cpuStart[$p.Id] } else { 0.0 }
    $cpuDelta += ($p.CPU - $prev)
}
$avgCpuPct = ($cpuDelta / ($elapsed * $cores)) * 100.0
$avgMb = ($samples | Measure-Object -Average).Average

Write-Host ("Average RAM: {0:N1} MB | Peak RAM: {1:N1} MB | Limit: 180 MB" -f $avgMb, $peakMb)
Write-Host ("Average Idle CPU: {0:N2}% | Limit: 1.00%" -f $avgCpuPct)

Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
if ($peakMb -gt 180 -or $avgCpuPct -gt 1.0) { exit 1 }
exit 0
