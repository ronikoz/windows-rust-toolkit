param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference='Stop'
$ws=Join-Path (Get-AppxPackage MicrosoftWindows.WindowsSandbox).InstallLocation 'wsb.exe'
$id=[guid]::NewGuid().ToString()
$base=[IO.Directory]::CreateTempSubdirectory('viewer-clean-').FullName
$inputDir=New-Item -ItemType Directory -Path "$base\input"
$out=New-Item -ItemType Directory -Path "$base\result"
foreach($name in 'event-viewer.exe','event-viewer-poc.exe'){Copy-Item -LiteralPath (Join-Path $Bin $name) -Destination $inputDir}
Copy-Item -LiteralPath "$PSScriptRoot\smoke-clean.ps1" -Destination $inputDir
$source=[Security.SecurityElement]::Escape($inputDir.FullName)
$dest=[Security.SecurityElement]::Escape($out.FullName)
@"
<Configuration>
<Networking>Disable</Networking><ClipboardRedirection>Disable</ClipboardRedirection><vGPU>Disable</vGPU>
<MappedFolders>
<MappedFolder><HostFolder>$source</HostFolder><SandboxFolder>C:\Viewer</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
<MappedFolder><HostFolder>$dest</HostFolder><SandboxFolder>C:\Report</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
</MappedFolders>
<LogonCommand><Command>powershell.exe -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File C:\Viewer\smoke-clean.ps1 -Bin C:\Viewer -Report C:\Report\result.json</Command></LogonCommand>
</Configuration>
"@ | Set-Content "$base\test.wsb" -Encoding utf8
Write-Host "Evidence directory $base"
& $ws start --id $id --config (Get-Content "$base\test.wsb" -Raw)
if($LASTEXITCODE){throw 'Sandbox startup failed'}
try {
    # Establish the interactive guest session required by LogonCommand.
    Start-Process -FilePath $ws -ArgumentList "connect --id $id" -WindowStyle Hidden
    for($i=0;$i -lt 120;$i++){
        Start-Sleep -Seconds 1
        if(Test-Path "$out\result.json"){Start-Sleep -Milliseconds 500;break}
    }
    $report=Get-Content "$out\result.json" -Raw | ConvertFrom-Json
    $report
    if($report.Result -ne 'passed' -or $report.GuiHash -ne (Get-FileHash "$Bin\event-viewer.exe").Hash -or $report.CliHash -ne (Get-FileHash "$Bin\event-viewer-poc.exe").Hash){throw 'Sandbox validation failed'}
}finally{
    & $ws stop --id $id
}
