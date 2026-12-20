#requires -Version 7.5
# Run in the repository root. Refreshes the advisory database, never uploads source.
param([string]$Audit='cargo-audit',[string]$Leaks='gitleaks')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
& $Leaks git . --redact --no-banner
& $Leaks git . --pre-commit --staged --redact --no-banner
$products=@('.', 'firewall', 'services', 'network', 'resource', 'remote/embedded', 'remote/macos', 'remote/experiments/decode-lab', 'remote/experiments/display-lab')
$expected=@($products | ForEach-Object { if($_ -eq '.'){'Cargo.lock'}else{"$_/Cargo.lock"} })
$tracked=@(git ls-files -- Cargo.lock '*/Cargo.lock')
if(Compare-Object $expected $tracked){throw 'Review Cargo.lock coverage before changing the active package list'}
foreach($dir in $products){
    & $Audit audit --file "$dir/Cargo.lock" --deny warnings
    cargo fmt --manifest-path "$dir/Cargo.toml" --check
    cargo metadata --format-version 1 --manifest-path "$dir/Cargo.toml" --filter-platform x86_64-pc-windows-msvc --all-features --locked --offline | Out-Null
}
cargo clippy --locked --offline --release --manifest-path resource/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --release --manifest-path resource/Cargo.toml
python scripts/package-inventory.py | Out-Null
cargo clippy --locked --offline --release --all-targets -- -D warnings
cargo test --locked --offline --release
cargo clippy --locked --offline --release --manifest-path firewall/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --release --manifest-path firewall/Cargo.toml
cargo clippy --locked --offline --release --manifest-path services/Cargo.toml --all-targets -- -D warnings
cargo clippy --locked --offline --release --manifest-path network/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --release --manifest-path services/Cargo.toml
cargo test --locked --offline --release --manifest-path network/Cargo.toml
& "$PSScriptRoot/test-endpoint-comparison.ps1"
Write-Host 'Local security checks passed.'
