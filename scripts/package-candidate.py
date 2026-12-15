"""Build an unsigned native review ZIP from a clean, committed checkout."""
from pathlib import Path
import hashlib
import json
import os
import runpy
import subprocess
import sys
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
if len(sys.argv) != 2:
    sys.exit("Pass a new output directory outside the repository.")
out = Path(sys.argv[1]).resolve()
if out.is_relative_to(root):
    sys.exit("Choose an external output directory.")
if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"]):
    sys.exit("Commit tracked changes before packaging.")
commit = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
out.mkdir(parents=True, exist_ok=False)
os.environ["RUSTFLAGS"] = "-C target-feature=+crt-static -C link-arg=/Brepro"
os.environ.pop("CARGO_ENCODED_RUSTFLAGS", None)
inventory = runpy.run_path(str(root / "scripts/package-inventory.py"))
native = inventory["inventory"](".")
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--offline", "--locked", "--filter-platform",
    inventory["TARGET"], "--format-version", "1"
]))
files = {name: Path(name).read_bytes() for name in ["LICENSE-MIT", "LICENSE-APACHE"]}
files["START-HERE.txt"] = Path("docs/TEST-ON-WINDOWS.txt").read_bytes()
for item in metadata["packages"]:
    if not item["source"]:
        continue
    base = Path(item["manifest_path"]).parent
    notices = [p for p in base.iterdir() if p.is_file() and
               p.name.upper().startswith(("LICENSE", "NOTICE", "COPYING"))]
    if not notices:
        sys.exit(f"Missing notices for {item['name']}")
    for path in notices:
        files[f"notices/{item['name']}-{item['version']}/{path.name}"] = path.read_bytes()
for n in (1, 2):
    build = out / f"build-{n}"
    subprocess.run(["cargo", "build", "--offline", "--locked", "--release",
                    "--target-dir", str(build)], check=True)
    for exe in ("event-viewer.exe", "event-viewer-poc.exe"):
        data = (build / "release" / exe).read_bytes()
        if files.setdefault(exe, data) != data:
            sys.exit(f"Build mismatch for {exe}")
files["inventory.json"] = json.dumps(native, sort_keys=True, indent=2).encode()
manifest = {
    "revision": commit, "state": "UNSIGNED - internal evaluation only",
    "compiler": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
    "flags": os.environ["RUSTFLAGS"],
    "sha256": {k: hashlib.sha256(v).hexdigest() for k, v in files.items()},
}
files["manifest.json"] = json.dumps(manifest, sort_keys=True, indent=2).encode()
archive = out / f"event-viewer-{commit[:12]}-unsigned.zip"
with zipfile.ZipFile(archive, "x") as z:
    for name, data in sorted(files.items()):
        z.writestr(zipfile.ZipInfo(name), data)
with zipfile.ZipFile(archive) as z:
    if z.testzip() or any(z.read(k) != v for k, v in files.items()):
        sys.exit("Archive verification failed")
print(archive, hashlib.sha256(archive.read_bytes()).hexdigest())
