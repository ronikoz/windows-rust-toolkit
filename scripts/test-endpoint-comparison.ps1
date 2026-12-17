$ErrorActionPreference='Stop'
. "$PSScriptRoot/endpoint-comparison.ps1"
$udp='UDP|Bound|::1|53|||123'
$tcp='TCP|Established|127.0.0.1|443|192.0.2.1|123|45'
$before=@{$udp=@(10); $tcp=@(20)}
$after=@{$udp=@(11); $tcp=@(20)}
$result=Compare-EndpointKeys $before $after @{}
if($result.Reused -ne 1 -or $result.Missing -ne 1){throw 'Lifetime or stable mismatch misclassified'}
$before[$udp]=@(11,10)
if((Compare-EndpointKeys $before $after @{$tcp=1}).Missing -ne 1){throw 'Duplicate lifetime masked an omission'}
$after[$udp]=@(0)
if((Compare-EndpointKeys $before $after @{$tcp=1}).Missing -ne 1){throw 'Unknown time hid missing data'}
$net=Get-NetstatKeys @(' UDP [::1]:53 *:* 123',' TCP 127.0.0.1:443 192.0.2.1:123 ESTABLISHED 45')
if(!$net.ContainsKey($tcp) -or !$net.ContainsKey($udp)){throw 'netstat parser mismatch'}
if($net.ContainsKey($tcp.Replace('192.0.2.1','192.0.2.2'))){throw 'Wrong peer'}
if((Compare-EndpointKeys $before $after $net).Missing){throw 'Present rows flagged'}
'Endpoint comparison fixtures passed'
