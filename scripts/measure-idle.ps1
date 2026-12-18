# Phase 6 part 2b check: start the portable app as a standard (non-admin)
# Windows user and measure its idle memory with a blank document.
#
#   ./scripts/measure-idle.ps1 -AppDir <unzipped portable folder> [-LimitMB 240]
#
# It makes a temporary standard user, copies the portable folder to a place
# that user can read, starts docugrid.exe as that user, waits for the window
# and its WebView2 helpers, and adds up the private memory of the app and
# every process it started. It fails when the app does not stay running,
# does not run as the standard user, has no WebView2, or uses more than the
# blueprint's idle target (160-240 MB). The user and the copy are removed
# afterwards.
param(
    [Parameter(Mandatory = $true)][string]$AppDir,
    [int]$LimitMB = 240,
    [int]$WaitSeconds = 25
)
$ErrorActionPreference = 'Stop'

$exe = Join-Path $AppDir 'docugrid.exe'
if (-not (Test-Path $exe)) { throw "docugrid.exe not found in $AppDir" }

$name = 'dgdcheck'
$plain = 'Dg!' + [guid]::NewGuid().ToString('N').Substring(0, 20)
$secure = ConvertTo-SecureString $plain -AsPlainText -Force
$copy = 'C:\Users\Public\DocuGrid-idle-check'
$app = $null
$tree = $null
$failed = @()
try {
    if (Get-LocalUser -Name $name -ErrorAction SilentlyContinue) { Remove-LocalUser -Name $name }
    New-LocalUser -Name $name -Password $secure -PasswordNeverExpires -AccountNeverExpires `
        -Description 'DocuGrid idle memory check (temporary)' | Out-Null
    Add-LocalGroupMember -Group 'Users' -Member $name
    $admins = Get-LocalGroupMember -Group 'Administrators' | Where-Object { $_.Name -like "*\$name" }
    if ($admins) { throw "$name must not be an administrator" }

    if (Test-Path $copy) { Remove-Item $copy -Recurse -Force }
    Copy-Item $AppDir $copy -Recurse
    $exe = Join-Path $copy 'docugrid.exe'

    $cred = New-Object System.Management.Automation.PSCredential(".\$name", $secure)
    $app = Start-Process -FilePath $exe -WorkingDirectory $copy -Credential $cred -LoadUserProfile -PassThru
    Write-Host "Started docugrid.exe as standard user $name (process $($app.Id)); waiting $WaitSeconds s"
    Start-Sleep -Seconds $WaitSeconds

    $all = Get-CimInstance Win32_Process
    $tree = @{}
    $todo = New-Object System.Collections.Queue
    $todo.Enqueue([uint32]$app.Id)
    while ($todo.Count -gt 0) {
        $id = $todo.Dequeue()
        $p = $all | Where-Object { $_.ProcessId -eq $id }
        if (-not $p) { continue }
        $tree[$id] = $p
        foreach ($c in ($all | Where-Object { $_.ParentProcessId -eq $id })) {
            if (-not $tree.ContainsKey($c.ProcessId)) { $todo.Enqueue([uint32]$c.ProcessId) }
        }
    }
    if (-not $tree.ContainsKey([uint32]$app.Id)) {
        $failed += "docugrid.exe stopped within $WaitSeconds s (exit code $($app.ExitCode))"
    } else {
        $owner = Invoke-CimMethod -InputObject $tree[[uint32]$app.Id] -MethodName GetOwner
        if ($owner.User -ne $name) { $failed += "docugrid.exe runs as $($owner.User), not as $name" }
    }
    $webview = @($tree.Values | Where-Object { $_.Name -eq 'msedgewebview2.exe' })
    if ($webview.Count -eq 0) { $failed += 'no WebView2 process started (the window did not open)' }

    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
    $private = 0; $workingSet = 0
    $rows = foreach ($p in $tree.Values) {
        $c = $perf | Where-Object { $_.IDProcess -eq $p.ProcessId } | Select-Object -First 1
        $priv = if ($c) { [int64]$c.WorkingSetPrivate } else { 0 }
        $private += $priv; $workingSet += [int64]$p.WorkingSetSize
        [pscustomobject]@{ Process = $p.Name; Id = $p.ProcessId; PrivateMB = [math]::Round($priv / 1MB, 1); WorkingSetMB = [math]::Round($p.WorkingSetSize / 1MB, 1) }
    }
    $rows | Sort-Object PrivateMB -Descending | Format-Table -AutoSize | Out-String | Write-Host
    $totalMB = [math]::Round($private / 1MB)
    $wsMB = [math]::Round($workingSet / 1MB)
    Write-Host "Idle memory with a blank document: $totalMB MB private ($wsMB MB working set incl. shared) across $($tree.Count) processes"
    if ($env:GITHUB_ENV) { "IDLE_MB=$totalMB" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8 }
    if ($totalMB -gt $LimitMB) { $failed += "idle memory $totalMB MB is over the blueprint target of $LimitMB MB" }
}
finally {
    if ($app) {
        # Only the app and the processes it started.
        $ids = @([uint32]$app.Id)
        if ($tree) { $ids += $tree.Keys }
        $ids | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Seconds 2
    }
    Remove-Item $copy -Recurse -Force -ErrorAction SilentlyContinue
    Remove-LocalUser -Name $name -ErrorAction SilentlyContinue
}

if ($failed.Count -gt 0) {
    $failed | ForEach-Object { Write-Host "FAIL  $_" }
    exit 1
}
Write-Host "PASS  clean run as a standard (non-admin) user, idle memory within the blueprint target (160-$LimitMB MB)"
exit 0
