#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
target=$(rustc -vV | sed -n 's/^host: //p')
[[ "$target" == *-apple-darwin ]] || exit 2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export MACOSX_DEPLOYMENT_TARGET=11.0
out=$(mktemp -d "$PWD/target-ui.XXXXXXXX")
echo "Output $out"
bundle="$out/Remote Manager.app"
bin="$bundle/Contents/MacOS"
mkdir -p "$bin"
cargo build --release --locked --target "$target" --features ssh --example remote-ssh
cp "$CARGO_TARGET_DIR/$target/release/examples/remote-ssh" "$bin/"
swiftc -target "$(uname -m)-apple-macosx$MACOSX_DEPLOYMENT_TARGET" -O -framework AppKit app/Main.swift -o "$bin/RemoteManager"
mkdir -p "$bundle/Contents/Resources"
cp ../../LICENSE-MIT ../../LICENSE-APACHE "$bundle/Contents/Resources/"
cp app/Info.plist "$bundle/Contents/"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --options runtime -s - "$bin/remote-ssh"
codesign --force --options runtime -s - "$bundle"
codesign --verify --strict --deep "$bundle"
ditto -c -k --keepParent "$bundle" "$out/Remote-Manager-macOS-$target.zip"
if [[ ${1:-} == --test ]]; then
  export SSH_FIXTURE
  SSH_FIXTURE=$(cargo test --target "$target" --locked --features engines --lib --no-run --message-format=json |
    python3 -c 'import sys,json; print([o["executable"] for o in map(json.loads,sys.stdin) if o.get("executable")][0])')
  mkdir "$out/test"
  ditto -x -k "$out/Remote-Manager-macOS-$target.zip" "$out/unpacked"
  unpacked="$out/unpacked/Remote Manager.app"
  codesign --verify --strict --deep "$unpacked"
  for file in RemoteManager remote-ssh; do
    exe="$unpacked/Contents/MacOS/$file"
    test -x "$exe"
    cmp "$bin/$file" "$exe"
    xcrun vtool -show-build "$exe" | grep -E 'minos +11[.]0([.]0)?$'
  done
  python3 app/fixture.py "$unpacked" "$out/test"
  codesign --verify --strict --deep "$unpacked"
fi
printf 'Archive: %s\n' "$out/Remote-Manager-macOS-$target.zip"
