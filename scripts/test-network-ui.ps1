#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\..\network\target\release\network-viewer.exe")
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class NetworkWindow{
 [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32",EntryPoint="SendMessageW")] public static extern IntPtr Send(IntPtr h,int m,int w,IntPtr l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Read(IntPtr h,int m,int w,StringBuilder l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Write(IntPtr h,int m,int w,string l);
}
'@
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
 function Control($id){[NetworkWindow]::GetDlgItem($h,$id)}
 function Read-Field($id){
    $s=[Text.StringBuilder]::new(8192)
    [void][NetworkWindow]::Read((Control $id),13,$s.Capacity,$s)
    $s.ToString()
 }
 function Set-Field($id,$v){[void][NetworkWindow]::Write((Control $id),12,0,$v)}
 function Invoke-Button($id){[void][NetworkWindow]::Send((Control $id),245,0,0)}
 function Count-Rows{[NetworkWindow]::Send((Control 30),4100,0,0).ToInt32()}

 Wait-Policy {(Count-Rows) -gt 0}
 $total=Count-Rows
 foreach($id in 40..43){
    Invoke-Button $id
    $count=[int]([regex]::Match((Read-Field $id),'\d+$').Value)
    if($count -ne (Count-Rows)){throw 'Quick view count mismatch'}
 }
 Invoke-Button 41
 Set-Field 5 ([guid]::NewGuid().ToString())
 if((Count-Rows) -or (Read-Field 32) -notlike 'No matches*'){throw 'No-match guidance missing'}
 Invoke-Button 6
 if((Count-Rows) -ne $total){throw 'Clear did not restore All'}
 $palette=Read-Field 13
 Invoke-Button 13
 if($palette -ne 'High contrast' -and (Read-Field 13) -eq $palette){throw 'Palette unchanged'}
 Invoke-Button 13
 Set-Field 5 'TCP Listen'
 if(!(Count-Rows) -or (Read-Field 31) -notmatch 'TCP listener'){throw 'No TCP listener'}
 $port=[regex]::Match((Read-Field 31),'Local: \S+:(\d+)\r?\nRemote:').Groups[1].Value
 if(!$port){throw 'No local port'}
 Set-Field 5 "TCP Listen L:$port"
 if(!(Count-Rows)){throw 'Local search failed'}
 Set-Field 5 "TCP Listen R:$port"
 if(Count-Rows){throw 'False peer'}
 Set-Field 5 'UDP'
 if(!(Count-Rows) -or (Read-Field 31) -notmatch 'UDP binding'){throw 'UDP detail missing'}
 Invoke-Button 12
 if((Read-Field 31) -notmatch 'Network investigation    /    Snapshot started'){throw 'Draft missing'}
 Set-Field 5 ([guid]::NewGuid().ToString())
 if((Count-Rows) -or (Read-Field 31)){throw 'Stale endpoint'}
 Invoke-Button 6
 Invoke-Button 7
 Wait-Policy {(Count-Rows) -gt 0}
 'Network GUI passed'
}finally{
 if(!$p.HasExited){
    # Process.Refresh can select another top-level window after the last UI action.
    [uint32]$ownerId=0
    if($h -ne [intptr]::Zero){
        [void][NetworkWindow]::GetWindowThreadProcessId($h,[ref]$ownerId)
        if($ownerId -eq $p.Id){
            [void][NetworkWindow]::PostMessageW($h,16,[intptr]::Zero,[intptr]::Zero)
        }
    }
    if(!$p.WaitForExit(4000)){$p.Kill();throw 'Window failed to close'}
 }
 $p.Dispose()
}
