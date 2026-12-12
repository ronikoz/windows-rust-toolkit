param([string]$Exe = ".\target\debug\event-viewer-poc.exe")
$ErrorActionPreference='Stop'
foreach($channel in 'Application','System'){
    $lines = @(& $Exe $channel 50)
    if($LASTEXITCODE -ne 0 -or $lines.Count -ne 50){throw "Incomplete $channel sample"}
    $rows = @($lines | ConvertFrom-Json)
    $anchor = [long]$rows[0].record_id
    $expected = @(Get-WinEvent -LogName $channel -FilterXPath "*[System[EventRecordID <= $anchor]]" -MaxEvents 50)
    if($expected.Count -ne 50){throw "Reference window unavailable"}
    for($i=0;$i -lt 50;$i++){
        $r=$rows[$i]
        $e=$expected[$i]
        if($r.channel -cne $e.LogName -or $r.record_id -ne $e.RecordId -or
           $r.provider -cne $e.ProviderName -or $r.event_id -ne $e.Id -or
           $r.level -ne $e.Level -or ([datetimeoffset]$r.utc).UtcTicks -ne $e.TimeCreated.ToUniversalTime().Ticks){
            throw "$channel mismatch at offset $i"
        }
    }
    "$channel 50/50 matched"
}
