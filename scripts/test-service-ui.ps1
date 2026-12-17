#requires -Version 7.5
param([string]$Exe="$PSScriptRoot\..\services\target\release\service-viewer.exe")
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ServiceWindow{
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
 function Control($id){[ServiceWindow]::GetDlgItem($h,$id)}
 function Read-Field($id){
    $s=[Text.StringBuilder]::new(8192)
    [void][ServiceWindow]::Read((Control $id),13,$s.Capacity,$s)
    $s.ToString()
 }
 function Set-Field($id,$v){[void][ServiceWindow]::Write((Control $id),12,0,$v)}
 function Invoke-Button($id){[void][ServiceWindow]::Send((Control $id),245,0,0)}
 function Count-Rows{[ServiceWindow]::Send((Control 30),4100,0,0).ToInt32()}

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
 Set-Field 5 'EventLog'
 if((Read-Field 31) -notmatch 'EventLog' -or (Read-Field 31) -notmatch 'Depends on:'){throw 'Service detail mismatch'}
 Invoke-Button 12
 if((Read-Field 31) -notmatch 'Service investigation:'){throw 'Draft missing'}
 Set-Field 5 ([guid]::NewGuid().ToString())
 if((Count-Rows) -or (Read-Field 31)){throw 'Stale service'}
 Invoke-Button 6
 Invoke-Button 7
 Wait-Policy {(Count-Rows) -gt 0}
 'Service GUI passed'
}finally{
 if(!$p.HasExited){
    # Process.Refresh can select another top-level window after the last UI action.
    [uint32]$ownerId=0
    if($h -ne [intptr]::Zero){
        [void][ServiceWindow]::GetWindowThreadProcessId($h,[ref]$ownerId)
        if($ownerId -eq $p.Id){
            [void][ServiceWindow]::PostMessageW($h,16,[intptr]::Zero,[intptr]::Zero)
        }
    }
    if(!$p.WaitForExit(4000)){$p.Kill();throw 'Window failed to close'}
 }
 $p.Dispose()
}
