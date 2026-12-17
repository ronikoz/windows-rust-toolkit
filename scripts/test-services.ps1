param([string]$Exe = "$PSScriptRoot\..\services\target\release\service-snapshot.exe")
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$before=@(Get-CimInstance Win32_Service -OperationTimeoutSec 20)
$expected=@($before | ForEach-Object {
    $id=if($_.ProcessId -and $_.State -in 'Running','Paused','Pause Pending','Continue Pending'){ $_.ProcessId }
    "$($_.Name)|$($_.State)|$id"
})
$rows=@(& $Exe | ConvertFrom-Json)
$actual=@($rows | ForEach-Object {"$($_.name)|$($_.state)|$($_.pid)"})
$diff=@(Compare-Object $expected $actual -CaseSensitive)
"Windows $($expected.Count), Rust $($actual.Count), unmatched rows $($diff.Count)"
$config=@{}
foreach($item in $before){$config[$item.Name]=$item.StartMode}
$checked=0
foreach($item in $rows){
    if($item.startup -and $config.ContainsKey($item.name) -and $config[$item.name] -ne "Unknown"){
        if($item.startup -ne $config[$item.name]){throw 'Startup mode differs'}
        $checked++
    }
}
if(!$checked){throw 'No readable startup data'}
"Startup modes matched for $checked services"
$reference=Get-Service -Name EventLog
$service=$rows | Where-Object name -eq EventLog
if(!$service -or $null -eq $service.dependencies -or (($service.dependencies | Sort-Object) -join ',') -ne (($reference.ServicesDependedOn.Name | Sort-Object) -join ',')){throw 'Dependency mismatch'}
if(!$actual.Count){throw 'Empty snapshot'}
if($diff.Count){
    $after=@(Get-CimInstance Win32_Service -OperationTimeoutSec 20 | ForEach-Object {
        $id=if($_.ProcessId -and $_.State -in 'Running','Paused','Pause Pending','Continue Pending'){ $_.ProcessId }
        "$($_.Name)|$($_.State)|$id"
    })
    if(@(Compare-Object $after $actual -CaseSensitive).Count){throw 'Neither reference matched. Investigate visibility or service transitions.'}
    'Matched second reference after a changing first snapshot'
}
if(@(& $Exe ([guid]::NewGuid().ToString())).Count){throw 'Unexpected match'}
if(!(@(& $Exe 'eVeNtLoG' | ConvertFrom-Json).name -contains 'EventLog')){throw 'EventLog missing'}
