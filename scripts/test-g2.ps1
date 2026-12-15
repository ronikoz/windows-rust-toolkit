#requires -Version 7.5
param([string]$Exe='.\target\debug\event-viewer-poc.exe')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false
foreach($name in 'Application','System','Security','NoSuchChannelXYZ','Synced-Passkey-Provider/Operatonal','Microsoft-Windows-DNS-Client/Operational'){
    $state=& $Exe --status $name | ConvertFrom-Json
    if($LASTEXITCODE){throw 'status probe failed'}
    try{
        $log=Get-WinEvent -ListLog $name -Force -ErrorAction Stop
        $expected=if(!$log.IsEnabled){'disabled'}elseif($log.RecordCount -eq 0){'empty'}else{'readable'}
    }catch{
        if($_.FullyQualifiedErrorId -like 'LogInfoNoAccess*'){$expected='denied'}
        elseif($_.FullyQualifiedErrorId -like 'NoMatchingLogsFound*'){$expected='missing'}
        else{throw}
    }
    if($state.status -ne $expected){throw "status mismatch $name"}
    "$name $expected"
}
foreach($name in 'Application','System'){
    $rows=@(& $Exe $name 100 --message --local | ConvertFrom-Json -DateKind String)
    if($LASTEXITCODE -or $rows.Count -ne 100){throw 'incomplete query'}
    $events=@(Get-WinEvent -LogName $name -FilterXPath "*[System[EventRecordID <= $($rows[0].record_id)]]" -MaxEvents 100)
    $missing=0
    for($i=0;$i -lt 100;$i++){
        $r=$rows[$i]
        $e=$events[$i]
        if($r.record_id -ne $e.RecordId -or $r.message -cne $e.Message -or ([datetimeoffset]$r.local).Ticks -ne $e.TimeCreated.Ticks -or ([datetimeoffset]$r.local).UtcTicks -ne $e.TimeCreated.ToUniversalTime().Ticks){throw "$name message or local time mismatch at $i"}
        if($null -eq $r.message){
            $missing++
            if(!$r.message_error -or $r.PSObject.Properties['xml']){throw 'message error or XML opt-in mismatch'}
        }
    }
    "$name 100 matched including $missing unavailable"
}
$bad=Join-Path ([IO.Path]::GetTempPath()) ("invalid-"+[guid]::NewGuid()+".evtx")
try{
    [IO.File]::WriteAllBytes($bad,[byte[]]::new(128))
    $hash=(Get-FileHash $bad).Hash
    $rejected=$false
    try{Get-WinEvent -Path $bad -ErrorAction Stop | Out-Null}catch{$rejected=$true}
    $output=@(& $Exe --file $bad 1 2>$null)
    if(!$LASTEXITCODE -or !$rejected -or $output.Count -or (Get-FileHash $bad).Hash -ne $hash){throw 'invalid archive handling'}
    'Malformed file rejected unchanged'
}finally{if(Test-Path -LiteralPath $bad){Remove-Item -LiteralPath $bad}}
foreach($case in @('--scan-limit 3','--timeout-ms 1','--cancel-stdin')){
    $p=[Diagnostics.Process]::new()
    $p.StartInfo.FileName=(Resolve-Path $Exe).Path
    $p.StartInfo.Arguments="Application 10 --text UnlikelySearchToken12879 --message $case"
    $p.StartInfo.UseShellExecute=$false
    $p.StartInfo.CreateNoWindow=$true
    $p.StartInfo.RedirectStandardInput=$true
    $p.StartInfo.RedirectStandardError=$true
    $p.StartInfo.RedirectStandardOutput=$true
    try{
        [void]$p.Start()
        $stdout=$p.StandardOutput.ReadToEndAsync()
        if($case -eq '--cancel-stdin'){
            $progress=$p.StandardError.ReadLineAsync().WaitAsync([timespan]::FromSeconds(10)).GetAwaiter().GetResult()
            if($progress -notmatch '^scanned=250 '){throw 'no active progress'}
            $p.StandardInput.WriteLine('q')
        }
        $stderr=$p.StandardError.ReadToEndAsync()
        if(!$p.WaitForExit(3000)){throw 'stop timeout'}
        $reason=switch -Wildcard ($case){'--scan*'{'scan limit\) scanned=3 '};'--timeout*'{'deadline'};default{'cancelled'}}
        if($p.ExitCode -ne 2 -or $stdout.Result -or $stderr.Result -notmatch $reason){throw "wrong stop reason $case"}
        $stderr.Result.Trim()
    }finally{
        if(!$p.HasExited){$p.Kill()}
        $p.Dispose()
    }
}
# Reopen a different source after cancellation and verify no previous rows.
& "$PSScriptRoot\compare.ps1" -Exe $Exe
& "$PSScriptRoot\test-engine.ps1" -Exe $Exe
