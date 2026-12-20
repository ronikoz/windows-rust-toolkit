#requires -Version 7.4
# The build has no publishing credentials. Verify scanner bytes before execution.
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Set-Location (Split-Path $PSScriptRoot)
$tools=[IO.Directory]::CreateTempSubdirectory('toolkit-scanners-').FullName
function Install-Scanner([string]$Name,[string]$Url,[string]$Hash){
    $archive=Join-Path $tools "$Name.zip"
    Invoke-WebRequest -Uri $Url -OutFile $archive -TimeoutSec 120 -MaximumRetryCount 2
    if((Get-FileHash -LiteralPath $archive).Hash -ne $Hash){throw "Checksum mismatch for $Name"}
    $dest=Join-Path $tools $Name
    Expand-Archive -LiteralPath $archive -DestinationPath $dest
    $found=@(Get-ChildItem $dest -File -Recurse -Filter "$Name.exe")
    if($found.Count -ne 1){throw "Unexpected $Name archive"}
    $found[0].FullName
}
$audit=Install-Scanner cargo-audit 'https://github.com/rustsec/rustsec/releases/download/cargo-audit/v0.23.0/cargo-audit-x86_64-pc-windows-msvc-v0.23.0.zip' 'aafeb61206730029601a72e669a12231f8674427e6248d02f6cb382cb36d56b4'
$leaks=Install-Scanner gitleaks 'https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_windows_x64.zip' 'd29144deff3a68aa93ced33dddf84b7fdc26070add4aa0f4513094c8332afc4e'
python -B remote/experiments/connector-check/prepare.py
foreach($dir in '.', 'firewall', 'services', 'network', 'resource', 'remote/embedded', 'remote/macos', 'remote/experiments/decode-lab', 'remote/experiments/display-lab'){
    cargo fetch --manifest-path "$dir/Cargo.toml" --locked --target x86_64-pc-windows-msvc
}
& "$PSScriptRoot/check-security.ps1" -Audit $audit -Leaks $leaks
cargo build --locked --offline --release
cargo build --locked --offline --release --manifest-path firewall/Cargo.toml
cargo build --locked --offline --release --manifest-path services/Cargo.toml
cargo build --locked --offline --release --manifest-path network/Cargo.toml
git diff --exit-code -- '*.lock'
