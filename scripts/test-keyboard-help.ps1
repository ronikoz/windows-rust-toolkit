#requires -Version 7.5
param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference='Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class HelpTest {
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,int m,int w,int l);
 [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h,StringBuilder text,int size);
}
"@
foreach($app in 'event','network','service','firewall'){
 $p=Start-Process "$Bin\$app-viewer.exe" -PassThru
 try{
    $until=[datetime]::UtcNow.AddSeconds(20)
    do{
        Start-Sleep -Milliseconds 100
        $p.Refresh()
        if($p.HasExited -or [datetime]::UtcNow -gt $until){throw "$app failed to launch"}
    }while(!$p.MainWindowHandle)
    $h=$p.MainWindowHandle
    [void][HelpTest]::PostMessageW($h,256,112,0)
    do{
        Start-Sleep -Milliseconds 100
        $dialog=[HelpTest]::GetLastActivePopup($h)
        $label=[Text.StringBuilder]::new(128)
        [void][HelpTest]::GetWindowTextW($dialog,$label,128)
        if([datetime]::UtcNow -gt $until){throw "$app F1 dialog not found"}
    }while($dialog -eq $h -or $label.ToString() -ne 'Keyboard shortcuts and tips')
    [void][HelpTest]::PostMessageW($dialog,16,0,0)
    while([HelpTest]::IsWindow($dialog)){
        if([datetime]::UtcNow -gt $until){throw "$app dialog did not close"}
        Start-Sleep -Milliseconds 50
    }
    "$app F1 passed"
 }finally{
    if(!$p.HasExited){[void]$p.CloseMainWindow();if(!$p.WaitForExit(5000)){$p.Kill();throw "$app window did not close"}}
    $p.Dispose()
 }
}
