#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\..\network\target\release\network-snapshot.exe")
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
function Get-ReferenceRows {
 foreach($c in Get-NetTCPConnection){
  if($c.State -eq 'Bound'){continue}
  $peer=if($c.State -ne 'Listen'){"$($c.RemoteAddress)|$($c.RemotePort)"}else{'|'}
  "TCP|$($c.State)|$($c.LocalAddress)|$($c.LocalPort)|$peer|$($c.OwningProcess)"
 }
 foreach($c in Get-NetUDPEndpoint){"UDP|Bound|$($c.LocalAddress)|$($c.LocalPort)|||$($c.OwningProcess)"}
}
$before=@(Get-ReferenceRows)
$rows=@(& $Exe | ConvertFrom-Json)
$after=@(Get-ReferenceRows)
$actual=@($rows | ForEach-Object {"$($_.protocol)|$($_.state)|$($_.local_address)|$($_.local_port)|$($_.remote_address)|$($_.remote_port)|$($_.pid)"})
$stable=@($before | Where-Object {$_ -in $after} | Sort-Object -Unique)
$missing=@($stable | Where-Object {$_ -notin $actual})
$extra=@($actual | Where-Object {$_ -notin $before -and $_ -notin $after})
"$($actual.Count) rows, $($stable.Count) stable keys, $($missing.Count) missing, $($extra.Count) outside both references"
if(!$stable.Count -or $missing.Count){throw 'Stable endpoint mismatch'}
$net=netstat.exe -ano
$unconfirmed=@(foreach($entry in $extra){
  $f=$entry -split '\|'
  $address=if($f[2].Contains(':')){"[$($f[2])]"}else{$f[2]}
  $pattern='^\s*'+$f[0]+'\s+'+[regex]::Escape($address+':'+$f[3])+'\s+.*\s'+$f[-1]+'\s*$'
  if(!($net -match $pattern)){$entry}
})
"$($extra.Count-$unconfirmed.Count) additional local endpoints confirmed by netstat, $($unconfirmed.Count) unresolved"
if($unconfirmed.Count){throw 'Recheck endpoints outside all three snapshots'}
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
