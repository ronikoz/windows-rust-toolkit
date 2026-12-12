#requires -Version 7.5
param([string]$Exe='.\target\debug\event-viewer-poc.exe')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false
$folder=[IO.Directory]::CreateTempSubdirectory('evt-g3-').FullName
$source=Join-Path $folder 'input.evtx'
$csv=Join-Path $folder 'events.csv'
$json=Join-Path $folder 'events.jsonl'
$partial=Join-Path $folder 'partial.csv'
try{
    $ids=Get-WinEvent -LogName Application -MaxEvents 12
    $query="*[System["+(($ids | ForEach-Object {"EventRecordID=$($_.RecordId)"}) -join ' or ')+"]]"
    & wevtutil epl Application $source "/q:$query"
    if($LASTEXITCODE){throw 'fixture export failed'}
    $hash=(Get-FileHash $source).Hash
    $expected=@(Get-WinEvent -Path $source)
    if($expected.Count -ne 12){throw 'fixture changed'}
    foreach($dest in $csv,$json){
        & $Exe --file $source 3 --all-matches --message --xml --export $dest --confirm-export
        if($LASTEXITCODE){throw 'export failed'}
        if($dest -eq $csv){$rows=@(Import-Csv $dest)}
        else{$rows=@(Get-Content $dest | ConvertFrom-Json -DateKind String)}
        if($rows.Count -ne $expected.Count){throw 'count mismatch'}
        for($i=0;$i -lt $rows.Count;$i++){
            $r=$rows[$i]
            $e=$expected[$i]
            if($r.schema -ne 1 -or $r.scope -ne 'all-matches' -or $r.source_kind -ne 'evtx' -or $r.record_id -ne $e.RecordId -or $r.channel -cne $e.LogName -or $r.provider -cne $e.ProviderName -or $r.event_id -ne $e.Id -or $r.level -ne $e.Level -or ([datetimeoffset]$r.utc).UtcTicks -ne $e.TimeCreated.ToUniversalTime().Ticks -or [string]$r.message -cne [string]$e.Message -or ([xml]$r.xml).Event.System.EventRecordID -ne [string]$e.RecordId){throw "export mismatch at $i"}
        }
        "$([IO.Path]::GetExtension($dest)) 12 records matched"
        $prior=(Get-FileHash $dest).Hash
        & $Exe Application 1 --export $dest --confirm-export 2>$null
        if(!$LASTEXITCODE -or (Get-FileHash $dest).Hash -ne $prior){throw 'overwrite'}
    }
    & $Exe --file $source 1 --export $source --confirm-export 2>$null
    if(!$LASTEXITCODE -or (Get-FileHash $source).Hash -ne $hash){throw 'source changed'}
    & $Exe Application 10 --export $partial 2>$null
    if(!$LASTEXITCODE -or (Test-Path $partial)){throw 'missing confirmation'}
    & $Exe Application 10 --all-matches --scan-limit 2 --export $partial --confirm-export 2>$null
    if(!$LASTEXITCODE -or (Test-Path $partial)){throw 'scan limit published'}
    'q' | & $Exe Application 10 --all-matches --cancel-stdin --export $partial --confirm-export 2>$null
    if(!$LASTEXITCODE -or (Test-Path $partial) -or (Get-ChildItem -Force $folder -Filter '*.tmp')){throw 'cancellation cleanup failed'}
    & $Exe Application 1 --record-id $ids[0].RecordId --export $partial --confirm-export
    $one=@(Import-Csv $partial)
    if($LASTEXITCODE -or $one.Count -ne 1 -or $one[0].record_id -ne $ids[0].RecordId -or $one[0].xml){throw 'selection failed'}
    'Selection, confirmation, cancellation, scan limit, no overwrite and source integrity passed'
}finally{
    foreach($file in $source,$csv,$json,$partial){
        if(Test-Path -LiteralPath $file){Remove-Item -LiteralPath $file}
    }
    [IO.Directory]::Delete($folder)
}
