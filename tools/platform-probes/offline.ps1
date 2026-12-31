# PowerShell 5.1 / STA, dedicated test desktop. Never inject keys, use the system clipboard,
# disable adapters or change firewall policy. -RequireDisconnected checks the guest, not its host.
[CmdletBinding(DefaultParameterSetName='Binary')]
param(
    [Parameter(ParameterSetName='Binary')][string]$Exe = '',
    [Parameter(Mandatory=$true, ParameterSetName='Portable')][string]$PortableZip,
    [ValidateRange(1, 300)][int]$IdleSeconds = 30,
    [ValidateRange(1, 100)][int]$Cycles = 100,
    [switch]$RequireDisconnected
)

. "$PSScriptRoot\common.ps1"

function Assert-Disconnected {
    if (-not $RequireDisconnected) { return }
    foreach ($nic in [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
        if ($nic.NetworkInterfaceType -ne 'Loopback' -and $nic.OperationalStatus -eq 'Up') {
            throw 'An interface is up. Use a disposable disconnected VM; this probe never changes network settings.'
        }
    }
}

# Numeric snapshots only; no DNS queries. Do not store other processes' endpoints.
function Assert-NoEndpoints($Process) {
    Assert-Disconnected
    if ($Process.HasExited) { throw 'Unexpected exit during observation' }
    $found = netstat.exe -ano | Where-Object { $_ -match "^\s*(TCP|UDP)\s+.*\s+$($Process.Id)\s*$" }
    if ($LASTEXITCODE -ne 0) { throw 'netstat failed' }
    if ($found) { throw 'Unexpected TCP or UDP endpoint owned by the app' }
}

function Invoke-ProbeStep([string]$Command, [string]$Event) {
    Send-ProbeCommand $Exe "--selftest-$Command"
    $result = Wait-ProbeEvent $Event 10000
    if ($null -eq $result -or $result.pid -ne $app.Process.Id) { throw "Missing $Event from the test process" }
    return $result
}

Assert-Desktop -IdleSeconds 0
Assert-Disconnected
$results = New-ResultDir 'offline'
$root = Join-Path ([IO.Path]::GetTempPath()) ('kwikpaste-test-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $root
$oldRoot = $env:KWIKPASTE_SELFTEST_DATA_ROOT
try {
    if ($PortableZip) {
        Expand-Archive -LiteralPath $PortableZip -DestinationPath $root
        $Exe = Join-Path $root 'KwikPaste\KwikPaste.exe'
        $data = Join-Path $root 'KwikPaste\data'
        if (-not (Test-Path (Join-Path $root 'KwikPaste\portable.txt')) -or (Test-Path $data)) {
            throw 'Expected a clean portable archive with its marker'
        }
        Remove-Item Env:KWIKPASTE_SELFTEST_DATA_ROOT -ErrorAction SilentlyContinue
    } else {
        $env:KWIKPASTE_SELFTEST_DATA_ROOT = $root
        $data = Join-Path $root 'data'
    }
    $Exe = Resolve-AppExe $Exe
    foreach ($phase in 'capture', 'reopen') {
        $dir = (New-Item -ItemType Directory -Path (Join-Path $results $phase)).FullName
        $app = $null
        try {
            Assert-Disconnected
            $app = Start-ProbeApp $Exe $dir -KeepState -Arguments @('--selftest-ui-panel','--renderer=software')
            Assert-NoEndpoints $app.Process
            if (-not (Select-String -SimpleMatch 'requested_renderer=software actual_renderer=software software_renderer=true' -Path $app.Stderr)) {
                throw 'WARP not confirmed'
            }
            $event = Invoke-ProbeStep "offline-$phase" 'offline'
            $expected = if ($phase -eq 'capture') { 'captured' } else { 'reopened' }
            if ($event.detail -ne $expected) { throw "Failed offline $phase; see $($app.Stderr)" }
            if (-not (Test-Path "$data\*\db\clipboard.db")) { throw 'Database is not under the isolated data directory' }
            $rounds = if ($phase -eq 'capture') { $Cycles } else { 1 }
            $latencies = for ($i = 0; $i -lt $rounds; $i++) {
                $shown = Invoke-ProbeStep 'show' 'shown'
                if (-not $shown.visible -or $shown.rendered -le 0 -or -not $shown.non_activating) { throw 'Invalid first frame' }
                if ($i -eq 0) { Assert-NoEndpoints $app.Process }
                $hidden = Invoke-ProbeStep 'hide' 'hidden'
                if ($hidden.visible) { throw 'Panel still visible' }
                [double]$shown.latency_ms
            }
            Start-Sleep -Seconds 2
            $before = Invoke-ProbeStep 'count' 'count'
            $cpu = $app.Process.TotalProcessorTime
            $watch = [Diagnostics.Stopwatch]::StartNew()
            do {
                Assert-NoEndpoints $app.Process
                Start-Sleep -Seconds 1
            } while ($watch.Elapsed.TotalSeconds -lt $IdleSeconds)
            $app.Process.Refresh()
            $percent = ($app.Process.TotalProcessorTime - $cpu).TotalSeconds * 100 / $watch.Elapsed.TotalSeconds
            $after = Invoke-ProbeStep 'count' 'count'
            if ($before.total -ne 2 -or $after.total -ne 2 -or $before.frames -lt $rounds -or $before.frames -ne $after.frames) {
                throw "History count or hidden rendering invariant failed: $($before.frames) -> $($after.frames)"
            }
            [pscustomobject]@{
                Phase = $phase; Portable = [bool]$PortableZip; DisconnectedRequired = [bool]$RequireDisconnected
                Cycles = $rounds; P95ms = Get-Percentile $latencies 95; IdleSeconds = $watch.Elapsed.TotalSeconds
                CpuPercentOfCore = $percent; HiddenFrames = $after.frames - $before.frames
                WorkingSetMiB = $app.Process.WorkingSet64 / 1MB; Threads = $app.Process.Threads.Count
            } | Tee-Object -Variable metrics | Format-List
            $metrics | Export-Csv (Join-Path $dir 'metrics.csv') -NoTypeInformation -Encoding UTF8
        } finally {
            Stop-ProbeApp $app $Exe
        }
        if ($app.Process.ExitCode -ne 0) { throw "Bad exit during $phase" }
    }
    Assert-Disconnected
    Write-Host "Synthetic WARP capture, FTS, plain paste and restart passed. Results: $results"
} finally {
    $env:KWIKPASTE_SELFTEST_DATA_ROOT = $oldRoot
    Remove-Item -LiteralPath $root -Recurse -Force
}
