param([string]$Exe = "$PSScriptRoot\..\services\target\release\service-viewer.exe")
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$expected=@(Get-CimInstance Win32_Service -OperationTimeoutSec 20 | ForEach-Object {
    $id=if($_.ProcessId -and $_.State -in 'Running','Paused','Pause Pending','Continue Pending'){ $_.ProcessId }
    "$($_.Name)|$($_.State)|$id"
})
$rows=@(& $Exe | ConvertFrom-Json)
$actual=@($rows | ForEach-Object {"$($_.name)|$($_.state)|$($_.pid)"})
$diff=@(Compare-Object $expected $actual -CaseSensitive)
"Windows $($expected.Count), Rust $($actual.Count), unmatched rows $($diff.Count)"
if(!$actual.Count -or $diff.Count){throw 'Snapshots differ. Check visibility and service changes.'}
if(@(& $Exe ([guid]::NewGuid().ToString())).Count){throw 'Unexpected match'}
if(!(@(& $Exe 'eVeNtLoG' | ConvertFrom-Json).name -contains 'EventLog')){throw 'EventLog missing'}
