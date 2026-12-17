#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\target\release\firewall-viewer.exe",[string]$Reader="$PSScriptRoot\target\release\examples\check.exe")
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class RuleWindow{
 [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32",EntryPoint="SendMessageW")] public static extern IntPtr Send(IntPtr h,int m,int w,IntPtr l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Read(IntPtr h,int m,int w,StringBuilder l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Write(IntPtr h,int m,int w,string l);
}
'@
$data=& $Reader|ConvertFrom-Json
if($LASTEXITCODE -or $data.partial -or !$data.rules.Count){throw 'Policy fixture unavailable'}
$clock=[Diagnostics.Stopwatch]::StartNew()
$h=[intptr]::Zero
$p=Start-Process -FilePath $Exe -PassThru
try{
 function Wait-Policy($condition){
    $until=[datetime]::UtcNow.AddSeconds(45)
    do{Start-Sleep -Milliseconds 30
       $p.Refresh()
       if($p.HasExited -or [datetime]::UtcNow -gt $until){throw 'Window exited or timed out'}
    }until((& $condition))
 }
 Wait-Policy {$p.MainWindowHandle -ne [intptr]::Zero}
 $h=$p.MainWindowHandle
 function Control($id){[RuleWindow]::GetDlgItem($h,$id)}
 function Read-Field($id){
    $s=[Text.StringBuilder]::new(8192)
    [void][RuleWindow]::Read((Control $id),13,$s.Capacity,$s)
    $s.ToString()
 }
 function Set-Field($id,$v){[void][RuleWindow]::Write((Control $id),12,0,$v)}
 function Invoke-Button($id){[void][RuleWindow]::Send((Control $id),245,0,0)}
 function Count-Rows{[RuleWindow]::Send((Control 30),4100,0,0).ToInt32()}
 Wait-Policy {(Count-Rows) -gt 0}
 "First rows in $($clock.ElapsedMilliseconds) ms"
 if((Read-Field 42) -ne 'Made by Ron Kozach'){throw 'Missing creator credit'}
 $counts=@($data.rules.Count,@($data.rules|Where-Object enabled).Count,@($data.rules|Where-Object direction -eq Inbound).Count,@($data.rules|Where-Object direction -eq Outbound).Count,@($data.rules|Where-Object action -eq Block).Count,@($data.rules|Where-Object enabled -eq $false).Count)
 foreach($i in 0..5){
    Invoke-Button (20+$i)
    if((Count-Rows) -ne $counts[$i]){throw "View $i count mismatch"}
 }
 Invoke-Button 20
 $detail=Read-Field 31
 Invoke-Button 12
 if((Read-Field 31) -notlike 'Subject: Review firewall rule*'){throw 'Ticket missing'}
 Invoke-Button 12
 if((Read-Field 31) -cne $detail){throw 'Details changed'}
 Set-Field 6 '65536'
 if((Count-Rows) -or (Read-Field 32) -notmatch '65535'){throw 'Invalid port accepted'}
 foreach($prefix in 'L:','R:',''){
 Set-Field 6 ($prefix+'443')
 $expected=@($data.rules|Where-Object {
    $rule=$_; $ports=switch($prefix){'L:'{$rule.local} 'R:'{$rule.remote} default{$rule.local+','+$rule.remote}}
    @((($ports) -split ',')|Where-Object {
        $_.Trim() -eq '443' -or ($_ -match '^(\d+)-(\d+)$' -and [int]$Matches[1] -le 443 -and [int]$Matches[2] -ge 443)
    }).Count
 })
 if((Count-Rows) -ne $expected.Count){throw 'Port count mismatch'}
 }
 Invoke-Button 11
 $times=foreach($i in 1..25){
    $clock.Restart()
    Set-Field 5 'TCP inbound'
    $clock.Elapsed.TotalMilliseconds
    Set-Field 5 ''
 }
 "Median search dispatch $([math]::Round(($times|Sort-Object)[12],2)) ms"
 Set-Field 5 'no-such-rule-31a98544'
 if((Count-Rows) -or (Read-Field 31) -notmatch 'No matching'){throw 'Stale details'}
 Invoke-Button 11
 Invoke-Button 13
 Invoke-Button 13
 Invoke-Button 10
 Wait-Policy {(Count-Rows) -eq $data.rules.Count}
 'Six views, details, ticket, port filtering, empty search, palette controls and refresh passed'
}finally{
 if(!$p.HasExited){
    # Process.Refresh can select another top-level window after the last UI action.
    [uint32]$ownerId=0
    if($h -ne [intptr]::Zero){
        [void][RuleWindow]::GetWindowThreadProcessId($h,[ref]$ownerId)
        if($ownerId -eq $p.Id){
            [void][RuleWindow]::PostMessageW($h,16,[intptr]::Zero,[intptr]::Zero)
        }
    }
    if(!$p.WaitForExit(4000)){$p.Kill();throw 'Window failed to close'}
 }
 $p.Dispose()
}
