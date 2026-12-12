param([string]$Bin='target\release',[int]$Runs=3)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
for($i=0;$i -lt $Runs;$i++){
foreach($name in 'native','egui'){
 $path=(Resolve-Path "$Bin\$name-probe.exe").Path
 $p=[Diagnostics.Process]::new()
 $p.StartInfo.FileName=$path
 $p.StartInfo.UseShellExecute=$false
 $p.StartInfo.CreateNoWindow=$true
 $timer=[Diagnostics.Stopwatch]::StartNew()
 [void]$p.Start()
 try{
 do{Start-Sleep -Milliseconds 10
 $p.Refresh()
 }until($p.MainWindowHandle -ne [intptr]::Zero -or $p.HasExited -or $timer.ElapsedMilliseconds -gt 8000)
 if($p.MainWindowHandle -eq [intptr]::Zero){throw "$name no window"}
 $ms=$timer.ElapsedMilliseconds
 Start-Sleep -Milliseconds 500
 $p.Refresh()
 $p.MainWindowTitle
 python "$PSScriptRoot\uia.py" $p.MainWindowHandle.ToInt64()
 $root=[Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
 Start-Sleep -Milliseconds 500
 $children=$root.FindAll([Windows.Automation.TreeScope]::Children,[Windows.Automation.Condition]::TrueCondition)
 $roles=@($children | ForEach-Object {$_.Current.ControlType.ProgrammaticName.Split('.')[-1]} | Group-Object | ForEach-Object {"$($_.Name)=$($_.Count)"})
 $walker=[Windows.Automation.TreeWalker]::ControlViewWalker
 $cursor=$walker.GetFirstChild($root)
 $sample=@()
 for($k=0;$cursor -and $k -lt 9;$k++){
 $sample+="$($cursor.Current.ControlType.ProgrammaticName.Split('.')[-1])/$($cursor.Current.Name)"
 $cursor=$walker.GetNextSibling($cursor)
 }
 $p.Refresh()
 $cpu=$p.TotalProcessorTime.TotalMilliseconds
 Start-Sleep -Milliseconds 2000
 $p.Refresh()
 [pscustomobject]@{name=$name;windowMs=$ms;rssMB=[math]::Round($p.WorkingSet64/1MB,1);cpuMs=$p.TotalProcessorTime.TotalMilliseconds-$cpu;bytes=(Get-Item $path).Length;roles=$roles -join ',';sample=$sample -join ','} | ConvertTo-Json -Compress
 }finally{if(!$p.HasExited){[void]$p.CloseMainWindow()
 if(!$p.WaitForExit(2000)){$p.Kill()}}
 $p.Dispose()}
}
}
