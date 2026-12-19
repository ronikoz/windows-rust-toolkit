#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
target=$(rustc -vV | sed -n 's/^host: //p')
[[ "$target" == *-apple-darwin ]] || exit 2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
out=$(mktemp -d "$PWD/target-ui.XXXXXXXX")
echo "Output $out"
bundle="$out/Remote Manager.app"
bin="$bundle/Contents/MacOS"
mkdir -p "$bin"
cargo build --release --locked --target "$target" --features ssh --example remote-ssh
cp "$CARGO_TARGET_DIR/$target/release/examples/remote-ssh" "$bin/"
swiftc -O -framework AppKit app/Main.swift -o "$bin/RemoteManager"
mkdir -p "$bundle/Contents/Resources"
cp ../../LICENSE-MIT ../../LICENSE-APACHE "$bundle/Contents/Resources/"
cp app/Info.plist "$bundle/Contents/"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force -s - "$bin/remote-ssh"
codesign --force -s - "$bundle"
codesign --verify --strict --deep "$bundle"
ditto -c -k --keepParent "$bundle" "$out/Remote-Manager-macOS-$target.zip"
if [[ ${1:-} == --test ]]; then
  export SSH_FIXTURE
  SSH_FIXTURE=$(cargo test --target "$target" --locked --features engines --lib --no-run --message-format=json |
    python3 -c 'import sys,json; print([o["executable"] for o in map(json.loads,sys.stdin) if o.get("executable")][0])')
  mkdir "$out/test"
  cp "$bin/RemoteManager" "$out/test/"
  cp "$bin/remote-ssh" "$out/test/client"
  cp app/fixture.py "$out/test/remote-ssh"
  chmod +x "$out/test/remote-ssh"
  cd "$out/test"
  python3 -c 'import subprocess; subprocess.run(["./RemoteManager", "--self-test"], timeout=60, check=True)'
  test -s split.png
fi
