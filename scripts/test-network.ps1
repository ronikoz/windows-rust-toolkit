#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\..\network\target\release\network-snapshot.exe")
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
. "$PSScriptRoot/endpoint-comparison.ps1"
function Get-ReferenceRows {
    $keys=@{}
    foreach($proto in 'TCP','UDP'){
        $connections=if($proto -eq 'TCP'){Get-NetTCPConnection}else{Get-NetUDPEndpoint}
        foreach($c in $connections){
            $peer='|'
            $state='Bound'
            if($proto -eq 'TCP'){
                if($c.State -eq 'Bound'){continue}
                $state=$c.State
                if($state -ne 'Listen'){$peer="$($c.RemoteAddress)|$($c.RemotePort)"}
            }
            $key="$proto|$state|$($c.LocalAddress)|$($c.LocalPort)|$peer|$($c.OwningProcess)"
            $tick=if($c.CreationTime -is [datetime]){$c.CreationTime.ToUniversalTime().Ticks}else{0}
            if(!$keys.ContainsKey($key)){$keys[$key]=@()}
            $keys[$key]+=$tick
        }
    }
    $keys
}
$before=Get-ReferenceRows
$first=netstat.exe -ano
$raw=@(& $Exe)
$last=netstat.exe -ano
$after=Get-ReferenceRows
$rows=@($raw | ConvertFrom-Json)
$actual=@{}
foreach($r in $rows){
    $actual["$($r.protocol)|$($r.state)|$($r.local_address)|$($r.local_port)|$($r.remote_address)|$($r.remote_port)|$($r.pid)"]=$true
}
$result=Compare-EndpointKeys $before $after $actual
"$($rows.Count) rows, $($result.Stable) stable keys, $($result.Missing) missing, $($result.Reused) changed lifetimes"
if(!$result.Stable -or $result.Missing){throw 'Stable endpoint mismatch'}
$net=Get-NetstatKeys ($first+$last)
$extra=@($actual.Keys | Where-Object {!$before.ContainsKey($_) -and !$after.ContainsKey($_)})
$unconfirmed=@($extra | Where-Object {!$net.ContainsKey($_)})
"$($extra.Count-$unconfirmed.Count) additional keys confirmed by netstat, $($unconfirmed.Count) unresolved"
if($unconfirmed.Count){throw 'Unconfirmed endpoint outside both reference pairs'}
$matched=0
foreach($entry in ($rows | Where-Object process | Sort-Object pid -Unique)){
    $p=Get-Process -Id $entry.pid -ErrorAction SilentlyContinue
    if(!$p -or !$p.Path -or !$p.StartTime){continue}
    if(([DateTimeOffset]$p.StartTime).ToUnixTimeMilliseconds() -ge $entry.captured_unix_ms){continue}
    if([IO.Path]::GetFileName($p.Path) -ne $entry.process){throw 'Process name mismatch'}
    $matched++
}
if(!$matched){throw 'No eligible process comparison'}
"$matched image names matched"
