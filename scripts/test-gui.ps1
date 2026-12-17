param([string]$Exe='target\release\event-viewer.exe',[switch]$Inspect,[ValidateRange(0,600)][int]$LiveSeconds=0)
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
$stream=Join-Path $folder 'stream.jsonl'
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
 Wait-Viewer {(Read-Control 32) -match 'Search complete|Page complete|partial'}
 if((Read-Control 46) -ne 'Last hour'){throw 'Last-hour shortcut mismatch'}
 if((Read-Control 32) -match 'Page complete'){
    Invoke-Control 13
    Wait-Viewer {(Read-Control 32) -match 'cancelled|Search complete|partial'}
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
 Invoke-Control 25
 $draft=Read-Control 31
 if($draft -notmatch 'Matching rows in view: [1-9]\d* of [1-9]\d*'){throw 'Missing recurrence count'}
 if(!$draft.Contains("Record ID: $($reference.RecordId)") -or !$draft.Contains('Event 8224') -or $draft.Contains('<Event')){throw 'Ticket draft mismatch'}
 Invoke-Control 25
 if((Read-Control 31) -cne $details){throw 'Ticket restore failed'}
 'Ticket draft and XML display verified'
 if((Get-RowCount) -gt 1){
    Invoke-Control 29
    Wait-Viewer {(Read-Control 31) -ne $details -and (Read-Control 31) -match '<EventRecordID>'}
    'Next similar changed record'
 }
 Invoke-Control 13
 Wait-Viewer {(Read-Control 32) -match 'cancelled|Search complete|partial'}
 Invoke-Control 16
 $watch.Restart()
 Invoke-Control 11
 Wait-Viewer {(Get-RowCount) -eq 500}
 "500 rows $($watch.ElapsedMilliseconds) ms"
 [void][ViewerTest]::PostMessageW($list,513,1,(30*65536+30))
 [void][ViewerTest]::PostMessageW($list,514,0,(30*65536+30))
 Wait-Viewer {(Read-Control 31) -match '<EventRecordID>'}
 if((Read-Control 31) -notmatch '<EventRecordID>(\d+)</EventRecordID>'){throw 'Missing anchor'}
 $anchor=[long]$Matches[1]
 $page=@(Get-WinEvent -LogName Application -FilterXPath "*[System[EventRecordID <= $anchor]]" -MaxEvents 500)
 if($page.Count -ne 500){throw 'History changed during comparison'}
 foreach($level in 1..3){
    $matchesAtLevel=@($page|Where-Object Level -eq $level)
    $id=25+$level
    if((Read-Control $id) -notmatch " +$($matchesAtLevel.Count)$"){throw "Wrong count for level $level"}
    if($matchesAtLevel.Count){
       $beforeJump=[ViewerTest]::Send($list,4108,-1,2).ToInt32()
       $order=@(foreach($offset in 1..500){$page[($beforeJump+$offset)%500]})
       $target=($order|Where-Object Level -eq $level|Select-Object -First 1).RecordId
       Invoke-Control $id
       Wait-Viewer {(Read-Control 31).Contains("<EventRecordID>$target</EventRecordID>")}
    }
 }
 'Severity counts and navigation matched Get-WinEvent'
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
 $instant=$reference.TimeCreated.ToUniversalTime()
 Set-Control 7 ($instant.ToString('o'))
 Invoke-Control 11
 Wait-Viewer {(Read-Control 32) -match 'Search complete' -and (Get-RowCount) -eq 0}
 if((Read-Control 31) -notmatch 'No matching events'){throw 'Expected empty range guidance'}
 Set-Control 6 ($instant.ToString('o'))
 Set-Control 7 ($instant.AddTicks(1).ToString('o'))
 Invoke-Control 11
 Wait-Viewer {(Read-Control 32) -match 'Search complete' -and (Get-RowCount) -eq 1}
 [void][ViewerTest]::PostMessageW($list,513,1,1966110)
 [void][ViewerTest]::PostMessageW($list,514,0,1966110)
 Wait-Viewer {(Read-Control 31).Contains("<EventRecordID>$($reference.RecordId)</EventRecordID>")}
 function Save-Snapshot([int]$button,[string]$dest){
 [void][ViewerTest]::PostMessageW([ViewerTest]::GetDlgItem($h,$button),245,0,0)
 Wait-Viewer {
    $popup=[ViewerTest]::GetLastActivePopup($h)
    $popup -ne [IntPtr]::Zero -and $popup -ne $h -and [ViewerTest]::GetDlgItem($popup,1) -ne [IntPtr]::Zero
 }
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
 Wait-Viewer {
    $caption=[Text.StringBuilder]::new(128)
    [void][ViewerTest]::Read([ViewerTest]::GetLastActivePopup($h),13,128,$caption)
    $caption.ToString() -eq 'Review export'
 }
 $pop=[ViewerTest]::GetLastActivePopup($h)
 $label=[Text.StringBuilder]::new(128)
 [void][ViewerTest]::Read($pop,13,128,$label)
 "Dialog $label"
 if($label.ToString() -ne 'Review export'){throw 'unexpected popup'}
 $confirm=if($button -eq 19){1}else{7}
 [void][ViewerTest]::PostMessageW([ViewerTest]::GetDlgItem([ViewerTest]::GetLastActivePopup($h),$confirm),245,0,0)
 Wait-Viewer {Test-Path -LiteralPath $dest}
 Wait-Viewer {(Read-Control 32) -match 'Saved \d+ rows'}
 }
 'Exact history start and exclusive end matched Get-WinEvent timestamp'
 Save-Snapshot 18 $dest
 $row=Get-Content -LiteralPath $dest | ConvertFrom-Json
 if($row.record_id -ne $reference.RecordId -or $row.xml -or $row.message -or $row.scope -ne 'selected' -or (Get-FileHash $source).Hash -ne $prior){throw 'snapshot failed'}
 'Archive and GUI metadata-only export verified'
 Invoke-Control 16
 Set-Control 1 'PowerShellCore/Operational'
 Invoke-Control 14
 Wait-Viewer {(Read-Control 32) -match 'Future events'}
 Invoke-Control 15
 Wait-Viewer {(Read-Control 32) -match 'paused'}
 $log='PowerShellCore/Operational'
 $before=(Get-WinEvent -LogName $log -MaxEvents 1).RecordId
 $timer=[Diagnostics.Stopwatch]::StartNew()
 while($timer.Elapsed.TotalSeconds -lt $LiveSeconds){
    & pwsh -NoProfile -NonInteractive -Command 'Get-Date | Out-Null'
    if($LASTEXITCODE -or $p.HasExited){throw 'Live activity failed'}
    if((Read-Control 32) -notmatch 'paused' -or (Get-RowCount) -ne 0){throw 'Paused view changed'}
    Start-Sleep -Milliseconds 750
 }
 & pwsh -NoProfile -NonInteractive -Command 'Get-Date | Out-Null'
 Wait-Viewer {(Read-Control 32) -match '[1-9]\d* retained'}
 Invoke-Control 15
 Wait-Viewer {(Get-RowCount) -gt 0}
 $after=(Get-WinEvent -LogName $log -MaxEvents 1).RecordId
 if($after -le $before){throw 'No independent live activity'}
 $expected=@(Get-WinEvent -LogName $log -FilterXPath "*[System[EventRecordID > $before and EventRecordID <= $after]]" -Oldest)
 Wait-Viewer {(Get-RowCount) -ge $expected.Count}
 Start-Sleep -Milliseconds 400
 Save-Snapshot 19 $stream
 $snapshot=@(Get-Content -LiteralPath $stream | ConvertFrom-Json -DateKind String)
 $actual=@($snapshot | Where-Object {$_.record_id -gt $before -and $_.record_id -le $after})
 if(($actual.record_id -join ',') -ne ($expected.RecordId -join ',')){throw 'Missing or reordered live records'}
 $all=@(Get-WinEvent -LogName $log -FilterXPath "*[System[EventRecordID >= $($snapshot[0].record_id) and EventRecordID <= $($snapshot[-1].record_id)]]" -Oldest)
 if(($snapshot.record_id -join ',') -ne ($all.RecordId -join ',')){throw 'Live snapshot sequence mismatch'}
 for($i=0;$i -lt $all.Count;$i++){
    $r=$snapshot[$i]
    $e=$all[$i]
    if($r.channel -cne $e.LogName -or $r.provider -cne $e.ProviderName -or $r.event_id -ne $e.Id -or $r.level -ne $e.Level -or ([datetimeoffset]$r.utc).UtcTicks -ne $e.TimeCreated.ToUniversalTime().Ticks){throw "GUI metadata mismatch at index $i"}
 }
 "Verified $($snapshot.Count) live IDs including $($expected.Count) in reference interval"
 $n=Get-RowCount
 & pwsh -NoProfile -NonInteractive -Command 'Get-Date | Out-Null'
 Wait-Viewer {(Get-RowCount) -gt $n}
 Invoke-Control 13
 Wait-Viewer {(Read-Control 32) -match 'Live stopped'}
 'Live, pause, resume and stop passed'
}finally{if(!$p.HasExited){[void]$p.CloseMainWindow()
 if(!$p.WaitForExit(3000)){$p.Kill()}}
 $p.Dispose()
 foreach($file in $source,$dest,$stream){if(Test-Path -LiteralPath $file){Remove-Item -LiteralPath $file}}
 [IO.Directory]::Delete($folder)}
