# Reference values are arrays of creation ticks. Zero means unavailable.
function Compare-EndpointKeys($Before,$After,$Actual) {
    $stable=0
    $missing=0
    $reused=0
    foreach($key in $Before.Keys){
        if(!$After.ContainsKey($key)){continue}
        $same=$Before[$key] -contains 0 -or $After[$key] -contains 0
        foreach($tick in $Before[$key]){
            if($After[$key] -contains $tick){$same=$true;break}
        }
        if(!$same){$reused++;continue}
        $stable++
        if(!$Actual.ContainsKey($key)){$missing++}
    }
    [pscustomobject]@{Stable=$stable; Missing=$missing; Reused=$reused}
}

function Get-NetstatKeys($Lines) {
    $keys=@{}
    foreach($line in $Lines){
        $fields=$line.Trim() -split '\s+'
        if($fields[0] -notin 'TCP','UDP'){continue}
        $tcp=$fields[0] -eq 'TCP'
        if(($tcp -and $fields.Count -ne 5) -or (!$tcp -and $fields.Count -ne 4)){continue}
        if($fields[1] -notmatch '^(.+):(\d+)$'){continue}
        $address=$Matches[1].Trim('[]')
        $port=$Matches[2]
        $peer='|'
        $state='Bound'
        if($tcp){
            $state=$fields[3].Replace('_','')
            if($state -eq 'Listening'){$state='Listen'}
            if($state -eq 'SynReceived' -or $state -eq 'SynRcvd'){$state='SynReceived'}
            if($state -ne 'Listen'){
                if($fields[2] -notmatch '^(.+):(\d+)$'){continue}
                $peer=$Matches[1].Trim('[]')+'|'+$Matches[2]
            }
        }
        $keys["$($fields[0])|$state|$address|$port|$peer|$($fields[-1])"]=$true
    }
    $keys
}
