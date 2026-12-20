"""Package a pre-vendored Mac kit. Invoke after prepare.py and cargo vendor --locked --versioned-dirs."""
from pathlib import Path
import hashlib
import stat
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[2]
vendor = Path(sys.argv[1]).resolve()
archive = Path(sys.argv[2]).resolve()
project = root / "remote/macos"
manifest = tomllib.loads((project / "Cargo.lock").read_text(encoding="utf8"))
expected = {f"{p['name']}-{p['version']}" for p in manifest["package"] if "source" in p}
assert expected == {d.name for d in vendor.iterdir() if d.is_dir()}
files=['LICENSE-APACHE','LICENSE-MIT','remote/demo.json','remote/example.json','remote/experiments/connector-check/prepare.py','remote/experiments/connector-check/patch_egfx.py','remote/experiments/connector-check/direct.rs.in','remote/experiments/connector-check/direct_tests.rs.in','remote/src/profiles.rs']+['remote/src/gui/'+n+'.rs' for n in ('ssh_session','rdp_session','transport','search','model','rdp_file')]+['remote/macos/'+n for n in ('Cargo.toml','Cargo.lock','README.md','verify.sh','src/main.rs','src/lib.rs','examples/remote-ssh.rs')]
files.remove("remote/macos/README.md")
files.append("remote/macos/Run Mac Checks.command")
files.append("remote/macos/START HERE.txt")
generated = root / "remote/experiments/connector-check/generated"
for name in ("async-dnssd-0.5.1", "winscard-0.5.0"):
    assert (generated / name / "Cargo.toml").is_file()
    files.extend(p.relative_to(root).as_posix() for p in (generated / name).rglob("*") if p.is_file())
seen = set()
digests = []
def add(name, data, executable=False, track=True):
    key = name.casefold()
    if key in seen:
        raise ValueError(f"Case collision {name}")
    seen.add(key)
    info = zipfile.ZipInfo("Remote-Manager-Mac/" + name)
    info.create_system = 3
    info.external_attr = (stat.S_IFREG | (0o755 if executable else 0o644)) << 16
    z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=3)
    if track:
        digests.append(hashlib.sha256(data).hexdigest() + "  " + name + "\n")

with zipfile.ZipFile(archive,"x") as z:
    for f in sorted(files):
        name = Path(f).name if f.endswith((".command", ".txt")) else f
        add(name, (root/f).read_bytes(), f.endswith((".command",".sh")))
    add(".cargo/config.toml",b'[source.crates-io]\nreplace-with="bundled"\n[source.bundled]\ndirectory="vendor"\n[net]\noffline=true\n')
    add("OFFLINE-KIT.sha256","".join(digests).encode(),track=False)
    for path in sorted(vendor.rglob("*")):
        if path.is_symlink():
            raise ValueError("Unexpected symlink")
        if path.is_file():
            data=path.read_bytes()
            add("vendor/"+path.relative_to(vendor).as_posix(),data,data.startswith(b"#!") and not data.startswith(b"#!["),False)
print(len(seen),archive.stat().st_size)
