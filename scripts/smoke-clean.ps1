# Windows PowerShell 5.1 compatible. Keep real records inside the test machine.
param([Parameter(Mandatory)][string]$Bin,[Parameter(Mandatory)][string]$Report)
$ErrorActionPreference='Stop'
$summary=[ordered]@{
    WindowsBuild=[Environment]::OSVersion.Version.ToString()
    Elevated=([Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())).IsInRole('Administrator')
    Result='failed'
}
try {
    $exe=Join-Path $Bin 'event-viewer-poc.exe'
    $gui=Join-Path $Bin 'event-viewer.exe'
    $summary.GuiHash=(Get-FileHash $gui).Hash
    $summary.CliHash=(Get-FileHash $exe).Hash
    $summary.Phase='enumerate'
    $names=@(& $exe --list | ForEach-Object {$_ | ConvertFrom-Json})
    if($LASTEXITCODE -or !$names.Count){throw 'channel list'}
    $summary.Channels=$names.Count
    $summary.Phase='compare'
    $rows=@(& $exe System 10 | ForEach-Object {$_ | ConvertFrom-Json})
    if($LASTEXITCODE -or !$rows.Count){throw 'read'}
    $id=[long]$rows[0].record_id
    $expected=@(Get-WinEvent -LogName System -FilterXPath "*[System[EventRecordID <= $id]]" -MaxEvents 10)
    if(($rows.record_id -join ',') -ne ($expected.RecordId -join ',')){throw 'oracle'}
    $summary.Matched=$rows.Count
    $summary.Phase='window'
    $p=Start-Process -FilePath $gui -PassThru
    try {
        Start-Sleep -Seconds 4
        $p.Refresh()
        if($p.HasExited -or !$p.MainWindowHandle -or !$p.Responding){throw 'window'}
    } finally {
        if(!$p.HasExited){
            [void]$p.CloseMainWindow()
            if(!$p.WaitForExit(5000)){$p.Kill();throw 'close'}
        }
    }
    if($p.ExitCode){throw 'window exit'}
    $summary.Result='passed'
} catch {
    $summary.ErrorType=$_.Exception.GetType().Name
    $summary.Exit=$LASTEXITCODE
    throw
} finally {
    $summary | ConvertTo-Json | Set-Content -LiteralPath $Report -Encoding UTF8
}
