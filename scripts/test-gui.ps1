param([string]$Exe='target\release\event-viewer.exe',[switch]$Inspect)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class ViewerTest {
 [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr h,int cmd);
 public static IntPtr GetLastActivePopup(IntPtr h){return GetWindow(h,6);}
 [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,int m,int w,IntPtr l);
 [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32",EntryPoint="SendMessageW")] public static extern IntPtr Send(IntPtr h,int msg,int w,IntPtr l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Read(IntPtr h,int msg,int w,StringBuilder l);
 [DllImport("user32",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr Write(IntPtr h,int msg,int w,string l);
 [DllImport("user32")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
}
'@
$p=[Diagnostics.Process]::new()
$p.StartInfo.FileName=(Resolve-Path $Exe).Path
$p.StartInfo.UseShellExecute=$false
$timer=[Diagnostics.Stopwatch]::StartNew()
$folder=[IO.Directory]::CreateTempSubdirectory('evt-g4-').FullName
$dest=Join-Path $folder 'selection.jsonl'
$source=Join-Path $folder 'sample.evtx'
[void]$p.Start()
try{
 function Wait-Viewer($condition){
    $end=[datetime]::UtcNow.AddSeconds(12)
    do{Start-Sleep -Milliseconds 25
    $p.Refresh()
    if($p.HasExited -or [datetime]::UtcNow -gt $end){throw "GUI timeout or exit at $condition"}
    }until((& $condition))
 }
 Wait-Viewer {$p.MainWindowHandle -ne [intptr]::Zero}
 $h=$p.MainWindowHandle
 function Read-Control([int]$id){
    $buf=[Text.StringBuilder]::new(65536)
    [void][ViewerTest]::Read([ViewerTest]::GetDlgItem($h,$id),13,$buf.Capacity,$buf)
    $buf.ToString()
 }
 function Set-Control([int]$id,[string]$value){[void][ViewerTest]::Write([ViewerTest]::GetDlgItem($h,$id),12,0,$value)}
 function Invoke-Control([int]$id){[void][ViewerTest]::Send([ViewerTest]::GetDlgItem($h,$id),245,0,0)}
 $list=[ViewerTest]::GetDlgItem($h,30)
 function Get-RowCount{[ViewerTest]::Send($list,4096+4,0,0).ToInt32()}
 Wait-Viewer {(Read-Control 32) -like '*channels*Run query*'}
 "Ready $($timer.ElapsedMilliseconds) ms, working set $($p.WorkingSet64)"
 if($Inspect){
    $image=[Drawing.Bitmap]::new(1400,1100)
    $graphics=[Drawing.Graphics]::FromImage($image)
    $dc=$graphics.GetHdc()
    [void][ViewerTest]::PrintWindow($h,$dc,2)
    $graphics.ReleaseHdc($dc)
    $image.Save((Join-Path $env:CARGO_TARGET_DIR 'empty.png'),[Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $image.Dispose()
    python "$PSScriptRoot\uia.py" $h.ToInt64()
 }
 if((Read-Control 6) -notmatch 'Z$'){throw 'UTC default missing'}
 if((Read-Control 46) -ne 'Last 24 hours'){throw 'Incorrect startup range'}
 if((Read-Control 132) -ne 'Made by Ron Kozach'){throw 'Missing author credit'}
 $theme=Read-Control 20
 if($theme -ne 'High contrast'){
    Invoke-Control 20
    if((Read-Control 20) -eq $theme){throw 'Palette did not switch'}
    Invoke-Control 20
    if((Read-Control 20) -ne $theme){throw 'Palette did not restore'}
 }
 foreach($preset in 21,22,23){
    Set-Control 7 '2026-01-01T00:00:00Z'
    [void][ViewerTest]::Send($h,273,$preset,0) # WM_COMMAND for time menu selections
    $hours=@(1,24,168)[$preset-21]
    $delta=[datetimeoffset]::UtcNow.AddHours(-$hours)-[datetimeoffset](Read-Control 6)
    if([math]::Abs($delta.TotalSeconds) -gt 5 -or (Read-Control 7)){throw 'UTC preset mismatch'}
 }
 'Author credit, palette policy and time presets passed'
 Invoke-Control 45
 Invoke-Control 45
 Invoke-Control 49
 Wait-Viewer {(Read-Control 32) -match 'exhausted|Page complete|partial'}
 if((Read-Control 46) -ne 'Last hour'){throw 'Last-hour shortcut mismatch'}
 if((Read-Control 32) -match 'Page complete'){
    Invoke-Control 13
    Wait-Viewer {(Read-Control 32) -match 'cancelled|exhausted|partial'}
 }
 Invoke-Control 50
 if((Get-RowCount) -ne 0){throw 'Home retained stale rows'}
 Invoke-Control 45
 'Quick investigation and home reset passed'
 Invoke-Control 16
 Set-Control 2 '8224'
 Set-Control 4 'VSS'
 $watch=[Diagnostics.Stopwatch]::StartNew()
 Invoke-Control 11
 Wait-Viewer {(Get-RowCount) -gt 0}
 "First results $($watch.ElapsedMilliseconds) ms"
 [void][ViewerTest]::PostMessageW($list,513,1,(30*65536+30))
 [void][ViewerTest]::PostMessageW($list,514,0,(30*65536+30))
 Wait-Viewer {(Read-Control 31) -match '<Event'}
 $details=Read-Control 31
 $reference=Get-WinEvent -FilterHashtable @{LogName='Application';ProviderName='VSS';Id=8224} -MaxEvents 1
 if(!$details.Contains("<EventRecordID>$($reference.RecordId)</EventRecordID>")){throw 'detail mismatch'}
 'Details matched Get-WinEvent'
 Invoke-Control 24
 if((Read-Control 31) -match '<Event' -or (Read-Control 24) -ne 'Show XML'){throw 'Hide XML failed'}
 Invoke-Control 24
 if((Read-Control 31) -cne $details){throw 'XML restore failed'}
 'XML display toggle preserved event details'
 Invoke-Control 13
 Wait-Viewer {(Read-Control 32) -match 'cancelled|exhausted|partial'}
 Invoke-Control 16
 $watch.Restart()
 Invoke-Control 11
 Wait-Viewer {(Get-RowCount) -eq 500}
 "500 rows $($watch.ElapsedMilliseconds) ms"
 Invoke-Control 12
 Wait-Viewer {(Get-RowCount) -eq 1000}
 Invoke-Control 13
 Wait-Viewer {(Read-Control 32) -match 'cancelled'}
 Set-Control 1 'Security'
 Invoke-Control 11
 Wait-Viewer {(Read-Control 32) -match 'denied|80070005'}
 if((Get-RowCount) -ne 0){throw 'stale rows'}
 'Paging, cancellation, denied access and stale row checks passed'
 & wevtutil epl Application $source "/q:*[System[EventRecordID=$($reference.RecordId)]]"
 if($LASTEXITCODE){throw 'fixture failed'}
 $prior=(Get-FileHash $source).Hash
 Set-Control 1 $source
 Invoke-Control 11
 Wait-Viewer {(Read-Control 32) -match 'exhausted' -and (Get-RowCount) -eq 1}
 [void][ViewerTest]::PostMessageW($list,513,1,1966110)
 [void][ViewerTest]::PostMessageW($list,514,0,1966110)
 Wait-Viewer {(Read-Control 31).Contains("<EventRecordID>$($reference.RecordId)</EventRecordID>")}
 [void][ViewerTest]::PostMessageW([ViewerTest]::GetDlgItem($h,18),245,0,0)
 Wait-Viewer {[ViewerTest]::GetLastActivePopup($h) -ne $h}
 Start-Sleep -Milliseconds 500
 $dlg=[ViewerTest]::GetLastActivePopup($h)
 $nameField=[ViewerTest]::GetDlgItem($dlg,1148)
 if(!$nameField.ToInt64()){$nameField=[ViewerTest]::GetDlgItem($dlg,1152)}
 if(!$nameField.ToInt64()){python "$PSScriptRoot\uia.py" $dlg.ToInt64() $dest
 if($LASTEXITCODE){throw 'filename entry failed'}
 }else{
 [void][ViewerTest]::Write($nameField,12,0,$dest)
 [void][ViewerTest]::PostMessageW([ViewerTest]::GetDlgItem($dlg,1),245,0,0)
 }
 Start-Sleep -Milliseconds 600
 $pop=[ViewerTest]::GetLastActivePopup($h)
 $label=[Text.StringBuilder]::new(128)
 [void][ViewerTest]::Read($pop,13,128,$label)
 "Dialog $label"
 if($label.ToString() -ne 'Review export'){throw 'unexpected popup'}
 [void][ViewerTest]::PostMessageW([ViewerTest]::GetDlgItem([ViewerTest]::GetLastActivePopup($h),7),245,0,0)
 Wait-Viewer {Test-Path -LiteralPath $dest}
 $row=Get-Content -LiteralPath $dest | ConvertFrom-Json
 if($row.record_id -ne $reference.RecordId -or $row.xml -or $row.message -or $row.scope -ne 'selected' -or (Get-FileHash $source).Hash -ne $prior){throw 'snapshot failed'}
 'Archive and GUI metadata-only export verified'
 Set-Control 1 'PowerShellCore/Operational'
 Invoke-Control 14
 Wait-Viewer {(Read-Control 32) -match 'Future events'}
 Invoke-Control 15
 Wait-Viewer {(Read-Control 32) -match 'paused'}
 & pwsh -NoProfile -NonInteractive -Command 'Get-Date | Out-Null'
 Wait-Viewer {(Read-Control 32) -match '[1-9]\d* retained'}
 Invoke-Control 15
 Wait-Viewer {(Get-RowCount) -gt 0}
 Invoke-Control 13
 Wait-Viewer {(Read-Control 32) -match 'Live stopped'}
 'Live, pause, resume and stop passed'
}finally{if(!$p.HasExited){[void]$p.CloseMainWindow()
 if(!$p.WaitForExit(3000)){$p.Kill()}}
 $p.Dispose()
 foreach($file in $source,$dest){if(Test-Path -LiteralPath $file){Remove-Item -LiteralPath $file}}
 [IO.Directory]::Delete($folder)}
