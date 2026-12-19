#!/bin/bash
# Local developer check, no elevated privileges.
set -eu -o pipefail
umask 077
cd -P "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="$PWD/build"
export CARGO_HOME="$PWD/.local-cargo"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_TARGET RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
log=$(mktemp "$PWD/Build-log.XXXXXX")
report=$(mktemp "$PWD/Report.XXXXXX")
mv "$report" "$report.txt"
report="$report.txt"
echo "Remote Manager for macOS  /  M1 native checks"
echo "Keep the full build log private. The short report contains only versions and test results."
result=0
/bin/sh remote/macos/verify.sh 2>&1 | tee "$log" || result=$?
{
  echo "Remote Manager M1  /  Native check"
  grep -E '^(macOS [0-9]|rustc [0-9]|cargo [0-9]|host: |test result: |test .*loopback.* \.\.\. |FAILED \(|Native engine tests finished)' "$log" || true
  if [ "$result" = 0 ]; then
    echo "PASS - native build and loopback test suite"
  else
    echo "INCOMPLETE - exit $result"
  fi
  echo "AppKit, interactive shells, and Windows desktop logon remain separate."
} > "$report"
cat "$report"
printf '\nShort report: %s\nPrivate log: %s\n' "$report" "$log"
exit "$result"
