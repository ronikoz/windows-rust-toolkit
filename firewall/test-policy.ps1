#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\target\release\examples\check.exe")
$ErrorActionPreference='Stop'
$times=foreach($i in 1..5){
    $snapshot=& $Exe | ConvertFrom-Json -Depth 8
    if($LASTEXITCODE -or $snapshot.partial -or $snapshot.reported -ne $snapshot.rules.Count){throw 'Incomplete snapshot'}
    $snapshot.ms
}
"Collector milliseconds: $times"
$profiles=Get-NetFirewallProfile -PolicyStore ActiveStore
$categories=@(Get-NetConnectionProfile | ForEach-Object { $_.NetworkCategory.ToString().Replace('DomainAuthenticated','Domain') })
foreach($p in $snapshot.profiles){
    $ref=$profiles | Where-Object Name -eq $p.name
    if(!$ref -or "$($p.enabled)" -ne "$($ref.Enabled)" -or $p.inbound -ne "$($ref.DefaultInboundAction)" -or $p.outbound -ne "$($ref.DefaultOutboundAction)" -or $p.active -ne ($categories -contains $p.name)){throw "Profile mismatch: $($p.name)"}
}
$store=@(Get-NetFirewallRule -PolicyStore ActiveStore)
$rules=@($store | Where-Object PolicyStoreSourceType -ne Dynamic)
$dynamic=$store.Count-$rules.Count
"Profiles matched. COM $($snapshot.rules.Count), ActiveStore $($store.Count), Dynamic $dynamic"
function Get-Key($r,$profile){
    "$($r.Enabled)|$($r.Direction)|$($r.Action)|$profile"
}
$actual=@($snapshot.rules|ForEach-Object {Get-Key $_ $_.profiles})
$expected=@($rules|ForEach-Object {Get-Key $_ ($_.Profile.ToString() -replace '^Any$','All')})
if(@(Compare-Object $actual $expected).Count){throw 'Rule multiset mismatch. Check source coverage and policy changes.'}
$diff=@(Compare-Object $snapshot.rules.name $rules.DisplayName).Count
"Rule enabled/direction/action/profile multisets matched. Unpaired display labels per side: $($diff/2)"
$map=@{}
foreach($rule in $rules){$map[$rule.InstanceID]=Get-Key $rule ($rule.Profile.ToString() -replace '^Any$','All')}
function Get-PortKey($key,$protocol,$local,$remote){
    if($protocol -notin 'TCP','UDP'){return "$key|$protocol"}
    $a=($local -join ',') -replace '^Any$','*' -replace ',$','' -replace '^RPC-EPMap$','RPCEPMap'
    $b=($remote -join ',') -replace '^Any$','*' -replace ',$','' -replace '^RPC-EPMap$','RPCEPMap'
    if($key -like '*|Inbound|*'){$a=$a -replace '^IPHTTPSIn$','IPHTTPS' -replace '^Ply2Disc$','PlayToDiscovery'}
    if($key -like '*|Outbound|*'){$b=$b -replace '^IPHTTPSOut$','IPHTTPS'}
    "$key|$protocol|$a|$b"
}
# Associations are readable on hosts that deny a direct filter-store query.
$expected=@($rules|Get-NetFirewallPortFilter|ForEach-Object {
    if(!$map.ContainsKey($_.InstanceID)){throw 'Missing association'}
    Get-PortKey $map[$_.InstanceID] $_.Protocol $_.LocalPort $_.RemotePort
})
$actual=@($snapshot.rules|ForEach-Object {Get-PortKey (Get-Key $_ $_.profiles) $_.protocol $_.local $_.remote})
$diff=@(Compare-Object $actual $expected)
if($diff.Count){throw "Port multiset differences: $($diff.Count)"}
"Protocol and TCP/UDP port multisets matched for $($actual.Count) rules."
