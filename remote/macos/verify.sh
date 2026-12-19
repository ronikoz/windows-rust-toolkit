#!/bin/sh
# Run from an extracted source kit or checkout. No sudo or changes to trust.
set -eu
step='locating the Mac source kit'
trap 'status=$?; if [ "$status" -ne 0 ]; then
  printf "FAILED (%s) %s\n" "$status" "$step" >&2
  printf "%s\n" "Redact paths, usernames, hosts and credentials before sharing diagnostics." >&2
fi' EXIT
fail() { printf '%s\n' "$1" >&2; exit 2; }
CDPATH='' cd -P "$(dirname "$0")"

step='native macOS preflight'
[ "$(uname -s)" = Darwin ] || fail 'Run this native check on macOS.'
for tool in sw_vers sysctl xcode-select xcrun cargo rustc; do
  command -v "$tool" >/dev/null || fail "Missing $tool"
done
arch=$(uname -m)
os=$(sw_vers -productVersion)
printf 'macOS %s (%s)\n' "$os" "$arch"
case "$arch" in
  arm64) target=aarch64-apple-darwin ;;
  x86_64)
    translated=$(sysctl -n sysctl.proc_translated 2>/dev/null || printf 0)
    [ "$translated" = 0 ] || fail 'Rosetta detected. Use a native arm64 terminal and Rust toolchain.'
    target=x86_64-apple-darwin ;;
  *) fail "Unsupported Mac architecture $arch" ;;
esac

step='checking source kit contents'
prepare=../experiments/connector-check/prepare.py
for file in Cargo.toml Cargo.lock src/lib.rs src/main.rs "$prepare" ../demo.json ../example.json \
  ../src/profiles.rs ../src/gui/model.rs ../src/gui/search.rs ../src/gui/rdp_file.rs \
  ../src/gui/rdp_session.rs ../src/gui/ssh_session.rs ../src/gui/transport.rs; do
  [ -f "$file" ] && [ -r "$file" ] || fail "Missing or unreadable $file. Keep the remote directory layout intact."
done

step='checking Xcode command line tools and macOS SDK'
xcode-select -p >/dev/null
xcrun --sdk macosx --find clang >/dev/null
sdk=$(xcrun --sdk macosx --show-sdk-path)
[ -d "$sdk" ] || fail 'Selected macOS SDK is unavailable.'
export SDKROOT="$sdk"
xcrun --sdk macosx --show-sdk-version

step='checking Rust host and native standard library'
rust_info=$(rustc -vV)
printf '%s\n' "$rust_info"
cargo -V
host=$(printf '%s\n' "$rust_info" | sed -n 's/^host: //p')
[ "$host" = "$target" ] || fail "Expected native Rust host $target, found $host."
libdir=$(rustc --print target-libdir --target "$target")
[ -d "$libdir" ] || fail "Missing Rust standard library for $target."

if [ -f ../../OFFLINE-KIT.sha256 ]; then
  step='checking bundled project and patch integrity'
  (cd ../.. && shasum -a 256 -c OFFLINE-KIT.sha256 >/dev/null)
  export CARGO_NET_OFFLINE=true
  [ -d ../../vendor ] || fail 'Missing vendor directory. Extract the complete ZIP.'
else
step='checking Python archive extraction support'
python3 -V
python3 -B -c 'import tarfile; from pathlib import Path; import inspect
if not hasattr(tarfile, "data_filter") or "newline" not in inspect.signature(Path.write_text).parameters:
    raise SystemExit("Use Python 3.13 with safe tar extraction support.")'

step='preparing checksum-verified Cargo path patches'
case "${CARGO_NET_OFFLINE:-false}" in
  true|1)
    for archive in winscard-0.5.0 async-dnssd-0.5.1; do
      [ -f "../experiments/connector-check/generated/$archive.crate" ] ||
        fail "Offline archive missing: $archive.crate"
    done ;;
esac
python3 -B "$prepare"

fi

# Override any cross-target default inherited from Cargo config.
step='native catalogue tests'
cargo test --locked --target "$target"
step='synthetic catalogue search'
search=$(cargo run --locked --target "$target" --quiet -- studio)
printf '%s\n' "$search"
case "$search" in *'Design Studio'*) ;; *) fail 'Expected Design Studio in search results.' ;; esac
step='synthetic RDP import'
result=$(printf '%s\n' 'full address:s:studio.example.invalid:3391' |
  cargo run --locked --target "$target" --quiet -- --rdp-stdin)
printf '%s\n' "$result"
[ "$result" = 'Review RDP destination   studio.example.invalid:3391' ] || fail 'Unexpected RDP import result.'
printf '%s\n' 'Catalogue and import checks passed. Checking protocol workers.'
step='native protocol worker tests with engines enabled'
cargo build --locked --target "$target" --features engines
cargo test --locked --target "$target" --features engines
step='two simultaneous SSH sessions and independent shutdown'
cargo test --locked --target "$target" --features engines --lib ssh_session::tests::loopback_concurrent_pair_survives_peer_close -- --exact
printf '%s\n' 'Native engine tests finished. Interactive desktop and shell checks remain separate.'
