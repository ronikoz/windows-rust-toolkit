param([string]$Bin='target\release',[switch]$Inspect,[switch]$CheckPreview)
$ErrorActionPreference='Stop'
foreach($name in 'event-viewer','event-viewer-gpui'){
 $file=Get-Item (Join-Path $Bin "$name.exe")
 $start=[Diagnostics.ProcessStartInfo]::new($file.FullName)
 $start.UseShellExecute=$false
 $start.CreateNoWindow=$true
 $clock=[Diagnostics.Stopwatch]::StartNew()
 $p=[Diagnostics.Process]::Start($start)
 try{
 while(!$p.MainWindowHandle){
 if($p.HasExited -or $clock.ElapsedMilliseconds -gt 10000){throw "$name did not show a window"}
 Start-Sleep -Milliseconds 15
 $p.Refresh()
 }
 $ms=$clock.ElapsedMilliseconds
 Start-Sleep -Seconds 2
 $p.Refresh()
 $cpu=$p.TotalProcessorTime
 Start-Sleep -Seconds 2
 $p.Refresh()
 $idleBytes=$p.WorkingSet64
 [pscustomobject]@{Name=$name;WindowMs=$ms;WorkingMiB=[math]::Round($idleBytes/1MB,3);CpuMs=($p.TotalProcessorTime-$cpu).TotalMilliseconds;FileMiB=[math]::Round($file.Length/1MB,2)}
 if($CheckPreview -and $name -eq 'event-viewer-gpui'){
 python "$PSScriptRoot\check-preview.py" $p.MainWindowHandle.ToInt64()
 if($LASTEXITCODE){throw 'Preview accessibility failed'}
 if($idleBytes -gt 60MB){throw 'Preview idle working set exceeded 60 MiB'}
 }
 if($Inspect){python "$PSScriptRoot\uia.py" $p.MainWindowHandle.ToInt64()
 if($LASTEXITCODE){throw 'UIA failed'}}
 }finally{
 if(!$p.HasExited){[void]$p.CloseMainWindow()
 if(!$p.WaitForExit(4000)){$p.Kill();Write-Warning "$name failed to close normally"}}
 $p.Dispose()
 }
}
