#requires -Version 7.5
param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference='Stop'
if(([Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())).IsInRole('Administrator')){
    throw 'Run under a non-elevated account'
}
$cli=Join-Path $Bin 'event-viewer-poc.exe'
$gui=Join-Path $Bin 'event-viewer.exe'
$info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path $cli).Path,'--live System 12')
$info.UseShellExecute=$false
$info.CreateNoWindow=$true
$info.RedirectStandardOutput=$true
$info.RedirectStandardError=$true
$live=[Diagnostics.Process]::Start($info)
try{
    $stdout=$live.StandardOutput.BaseStream.CopyToAsync([IO.Stream]::Null)
    $stderr=$live.StandardError.ReadToEndAsync()
    $window=Start-Process $gui -PassThru
    $count=0
    for($i=0;$i -lt 10;$i++){
        Start-Sleep -Milliseconds 500
        $window.Refresh()
        if($live.HasExited -or $window.HasExited -or !$window.MainWindowHandle){throw 'Expected both applications running'}
        $table=& "$env:SystemRoot\System32\netstat.exe" -ano
        if($LASTEXITCODE -or !($table -match '^\s*(TCP|UDP)\s')){throw 'Socket inventory unavailable'}
        if($table -match "^\s*(TCP|UDP)\s.*\s($($live.Id)|$($window.Id))\s*$"){throw 'Observed endpoint owned by test process'}
        $count++
    }
    if(!$live.WaitForExit(15000) -or $live.ExitCode -or $stderr.Result -notmatch 'subscribed future-only'){throw 'Live session failed'}
    "Non-elevated GUI and live CLI, $count socket samples, no owned TCP or UDP endpoints"
} finally {
    if(!$live.HasExited){$live.Kill()}
    if($window -and !$window.HasExited){
        [void]$window.CloseMainWindow()
        if(!$window.WaitForExit(5000)){$window.Kill();throw 'GUI did not close'}
    }
}
