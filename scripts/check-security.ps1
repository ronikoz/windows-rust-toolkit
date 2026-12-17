#requires -Version 7.5
# Run in the repository root. Refreshes the advisory database, never uploads source.
param([string]$Audit='cargo-audit',[string]$Leaks='gitleaks')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
& $Leaks git . --redact --no-banner
& $Leaks git . --pre-commit --staged --redact --no-banner
foreach($dir in '.', 'firewall', 'services', 'network', 'bench', 'experiments/gpui'){
    $auditArgs=@('audit','--file',"$dir/Cargo.lock")
    if($dir -in '.', 'firewall', 'services', 'network'){$auditArgs+=@('--deny','warnings')}
    & $Audit @auditArgs
    cargo fmt --manifest-path "$dir/Cargo.toml" --check
    cargo metadata --format-version 1 --manifest-path "$dir/Cargo.toml" --filter-platform x86_64-pc-windows-msvc --all-features --locked --offline | Out-Null
}
python scripts/package-inventory.py | Out-Null
cargo clippy --locked --offline --release --all-targets -- -D warnings
cargo test --locked --offline --release
cargo clippy --locked --offline --release --manifest-path firewall/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --release --manifest-path firewall/Cargo.toml
cargo clippy --locked --offline --release --manifest-path services/Cargo.toml --all-targets -- -D warnings
cargo clippy --locked --offline --release --manifest-path network/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --release --manifest-path services/Cargo.toml
cargo test --locked --offline --release --manifest-path network/Cargo.toml
cargo check --locked --offline --manifest-path bench/Cargo.toml --all-features
Write-Host 'Local security checks passed. Review all development warnings separately.'
