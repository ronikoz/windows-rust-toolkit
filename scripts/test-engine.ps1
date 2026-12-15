param([string]$Exe=".\target\debug\event-viewer-poc.exe")
$ErrorActionPreference='Stop'
$names=@(& $Exe --list | ConvertFrom-Json | Select-Object -ExpandProperty channel)
if($LASTEXITCODE -or !$names.Count -or (Compare-Object $names @(& wevtutil el) -CaseSensitive)){throw 'channel mismatch'}
"$($names.Count) channel names matched"
function Test-Archive([string]$Path){
    $before=(Get-FileHash -LiteralPath $Path).Hash
    $reference=@(Get-WinEvent -Path $Path)
    if($reference.Count -lt 6){throw 'need six events'}
    $rows=@('','q' | & $Exe --file $Path 3 --pages | ConvertFrom-Json)
    if($LASTEXITCODE -ne 2 -or $rows.Count -ne 6 -or ($rows.record_id -join ',') -ne ($reference[0..5].RecordId -join ',')){throw 'paging failed'}
    $first=$reference[0]
    $start=$reference[5].TimeCreated.ToUniversalTime()
    $end=$reference[1].TimeCreated.ToUniversalTime()
    $window=@($reference | Where-Object {$_.TimeCreated.ToUniversalTime() -ge $start -and $_.TimeCreated.ToUniversalTime() -lt $end})
    $slice=@(& $Exe --file $Path 100 --from $start.ToString('o') --to $end.ToString('o') --message --local --xml | ConvertFrom-Json -DateKind String)
    if($LASTEXITCODE -or !$slice.Count -or ($slice.record_id -join ',') -ne ($window.RecordId -join ',')){throw 'UTC window mismatch'}
    for($i=0;$i -lt $slice.Count;$i++){
        $actual=$slice[$i]
        $event=$window[$i]
        if($actual.message -cne $event.Message -or ([datetimeoffset]$actual.local).Ticks -ne $event.TimeCreated.Ticks -or ([datetimeoffset]$actual.utc).UtcTicks -ne $event.TimeCreated.ToUniversalTime().Ticks){throw 'time or message mismatch'}
        if(([xml]$actual.xml).Event.System.EventRecordID -ne [string]$event.RecordId){throw 'XML mismatch'}
    }
    $hits=@(& $Exe --file $Path 100 --text 'vSs' | ConvertFrom-Json)
    $page=@(& $Exe --file $Path 3 --page-text 'vSs' | ConvertFrom-Json)
    if($LASTEXITCODE -or ($page.record_id -join ',') -ne ($reference[0..2].RecordId -join ',')){throw 'page search mismatch'}
    $page=@(& $Exe --file $Path 3 --from $start.ToString('o') --to $end.ToString('o') --page-text 'vSs' | ConvertFrom-Json)
    if($LASTEXITCODE -or ($page.record_id -join ',') -ne ($window[0..2].RecordId -join ',')){throw 'time bounded page mismatch'}
    if($LASTEXITCODE -or ($hits.record_id -join ',') -ne ($reference.RecordId -join ',')){throw 'text mismatch'}
    $hits=@(& $Exe --file $Path 100 --text '.*XYZ.*')
    if($LASTEXITCODE -or $hits.Count){throw 'unexpected text match'}
    $term=$first.Message.Trim()
    if($term -and !$first.ToXml().Contains($term)){
        $hits=@(& $Exe --file $Path 100 --message --text $term | ConvertFrom-Json)
        $matchesExpected=@($reference | Where-Object {$_.Message.Contains($term)})
        if($LASTEXITCODE -or ($hits.record_id -join ',') -ne ($matchesExpected.RecordId -join ',')){throw 'message search mismatch'}
    }
    "$($slice.Count) UTC window rows matched, local time, text and XML passed"
    $expected=@($reference | Where-Object {$_.Id -eq $first.Id -and $_.Level -eq $first.Level -and $_.ProviderName -ceq $first.ProviderName})
    $rows=@(& $Exe --file $Path 100 --id $first.Id --provider $first.ProviderName --level $first.Level --xml | ConvertFrom-Json)
    if($LASTEXITCODE -or ($rows.record_id -join ',') -ne ($expected.RecordId -join ',') -or !$rows[0].xml){throw 'filter mismatch'}
    $excluded=@(& $Exe --file $Path 100 --id 8225)
    if($LASTEXITCODE -or $excluded.Count){throw 'ID exclusion failed'}
    $excluded=@(& $Exe --file $Path 100 --provider NoSuchProviderXYZ)
    if($LASTEXITCODE -or $excluded.Count){throw 'provider exclusion failed'}
    $excluded=@(& $Exe --file $Path 100 --level 1)
    if($LASTEXITCODE -or $excluded.Count){throw 'level exclusion failed'}
    if((Get-FileHash -LiteralPath $Path).Hash -ne $before){throw 'archive changed'}
    "$($rows.Count) filtered records matched, paging and hash checks passed"
}
# Explicit local test only. A temporary copy contains private metadata.
$fixture=Join-Path ([IO.Path]::GetTempPath()) ("evt-"+[guid]::NewGuid()+".evtx")
$ids=Get-WinEvent -FilterHashtable @{LogName='Application';ProviderName='VSS';Id=8224} -MaxEvents 8
$query="*[System["+(($ids | ForEach-Object {"EventRecordID=$($_.RecordId)"}) -join ' or ')+"]]"
try{
    & wevtutil epl Application $fixture "/q:$query"
    if($LASTEXITCODE){throw 'fixture export failed'}
    Test-Archive $fixture
}finally{
    if(Test-Path -LiteralPath $fixture){Remove-Item -LiteralPath $fixture}
}
