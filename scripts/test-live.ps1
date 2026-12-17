#requires -Version 7.5
param([string]$Exe='.\target\debug\event-viewer-poc.exe',[ValidateRange(0,240)][int]$PauseSeconds=0)
$ErrorActionPreference='Stop'
$name='PowerShellCore/Operational'
$p=[Diagnostics.Process]::new()
$p.StartInfo.FileName=(Resolve-Path $Exe).Path
$p.StartInfo.Arguments="--live $name $(25+$PauseSeconds) --controls"
$p.StartInfo.UseShellExecute=$false
$p.StartInfo.CreateNoWindow=$true
$p.StartInfo.RedirectStandardInput=$true
$p.StartInfo.RedirectStandardError=$true
$p.StartInfo.RedirectStandardOutput=$true
function Read-Ack {
    $p.StandardError.ReadLineAsync().WaitAsync([timespan]::FromSeconds(5)).GetAwaiter().GetResult()
}
try{
    $prior=(Get-WinEvent -LogName $name -MaxEvents 1).RecordId
    [void]$p.Start()
    $output=$p.StandardOutput.ReadToEndAsync()
    if((Read-Ack) -ne 'subscribed future-only'){throw 'subscription failed'}
    $p.StandardInput.WriteLine('p')
    if((Read-Ack) -notmatch 'paused=true'){throw 'pause failed'}
    Start-Sleep -Milliseconds (2500+1000*$PauseSeconds)
    $before=(Get-WinEvent -LogName $name -MaxEvents 1).RecordId
    & pwsh -NoProfile -NonInteractive -Command 'Get-Date | Out-Null'
    for($attempt=0;$attempt -lt 25;$attempt++){
        Start-Sleep -Milliseconds 200
        $after=(Get-WinEvent -LogName $name -MaxEvents 1).RecordId
        if($after -gt $before){break}
    }
    if($after -le $before){throw 'no reference activity'}
    Start-Sleep -Milliseconds 1500
    if($p.HasExited){throw $p.StandardError.ReadToEnd()}
    $p.StandardInput.WriteLine('r')
    $ack=Read-Ack
    if($ack -notmatch 'paused=false received=[1-9]'){throw "buffer empty $ack"}
    Start-Sleep -Milliseconds 400
    $p.StandardInput.WriteLine('q')
    if(!$p.WaitForExit(3000) -or $p.ExitCode){throw 'live stop failed'}
    $summary=$p.StandardError.ReadToEnd()
    if($summary -notmatch 'dropped=0 pending=0 gap=none-detected'){throw "gap $summary"}
    $rows=@($output.Result -split '\r?\n' | Where-Object {$_} | ConvertFrom-Json -DateKind String)
    if(!$rows.Count -or $rows[0].record_id -le $prior){throw 'historical replay'}
    $events=@(Get-WinEvent -LogName $name -FilterXPath "*[System[EventRecordID > $before and EventRecordID <= $after]]" -Oldest)
    $window=@($rows | Where-Object {$_.record_id -gt $before -and $_.record_id -le $after})
    if($window.Count -ne $events.Count){throw "live count mismatch $($window.Count)/$($events.Count)"}
    for($i=0;$i -lt $events.Count;$i++){
        $r=$window[$i]
        $e=$events[$i]
        if($r.channel -cne $e.LogName -or $r.record_id -ne $e.RecordId -or $r.provider -cne $e.ProviderName -or $r.event_id -ne $e.Id -or $r.level -ne $e.Level -or ([datetimeoffset]$r.utc).UtcTicks -ne $e.TimeCreated.ToUniversalTime().Ticks){throw "live mismatch $i"}
    }
    $all=@(Get-WinEvent -LogName $name -FilterXPath "*[System[EventRecordID >= $($rows[0].record_id) and EventRecordID <= $($rows[-1].record_id)]]" -Oldest)
    if(($all.RecordId -join ',') -ne ($rows.record_id -join ',')){throw 'live ID sequence mismatch'}
    "$($events.Count) live records matched. $($all.Count) IDs checked. $summary"
}finally{
    if(!$p.HasExited){$p.Kill()}
    $p.Dispose()
}
