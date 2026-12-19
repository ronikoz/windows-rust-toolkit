"""Package the firewall, network or service binaries with inventory and verification."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import zipfile

root = Path(__file__).resolve().parents[1]
services = sys.argv[2:] == ["--release", "--services"]
network = sys.argv[2:] == ["--release", "--network"]
resource = sys.argv[2:] == ["--release", "--resource"]
folder = "resource" if resource else "network" if network else "services" if services else "firewall"
project = root / folder
os.chdir(root)
release = resource or network or services or sys.argv[2:] == ["--release"]
if not release and len(sys.argv) != 2:
    sys.exit("Supply a new ZIP path outside the source tree.")
output = Path(sys.argv[1]).resolve()
if output.suffix.lower() != ".zip" or output.is_relative_to(root) or output.exists():
    sys.exit("Choose a new external ZIP.")
if release:
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"]):
        sys.exit("Tracked source changes must be committed first.")
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
tools = runpy.run_path(str(root / "scripts/package-inventory.py"))
inventory = tools["inventory"](folder)
os.environ["RUSTFLAGS"] = "-C target-feature=+crt-static -C link-arg=/Brepro"
os.environ.pop("CARGO_ENCODED_RUSTFLAGS", None)
args = ["--offline", "--locked", "--manifest-path", f"{folder}/Cargo.toml"]
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", *args, "--filter-platform", tools["TARGET"], "--format-version", "1"
]))
subprocess.run(["cargo", "build", *args, "--release", "--target", tools["TARGET"]], check=True)
directory = Path(metadata["target_directory"]) / tools["TARGET"] / "release"
files = {name: (root / name).read_bytes() for name in ["LICENSE-MIT", "LICENSE-APACHE"]}
for exe in (["resource-viewer.exe", "resource-snapshot.exe"] if resource else ["network-viewer.exe","network-snapshot.exe"] if network else ["service-viewer.exe", "service-snapshot.exe"] if services else ["firewall-viewer.exe"]):
    files[exe] = (directory / exe).read_bytes()
files["START-HERE.txt"] = (project / "START-HERE.txt").read_bytes()
files["inventory.json"] = json.dumps(inventory, sort_keys=True, indent=2).encode()
for crate in metadata["packages"]:
    if not crate["source"]:
        continue
    base = Path(crate["manifest_path"]).parent
    notices = [p for p in base.iterdir() if p.is_file()
               and p.name.upper().startswith(("LICENSE", "COPYING", "NOTICE"))]
    if not notices:
        sys.exit(f"Missing notices for {crate['name']}")
    for path in notices:
        files[f"notices/{crate['name']}-{crate['version']}/{path.name}"] = path.read_bytes()
if release:
    files["manifest.json"] = json.dumps({
        "product": "Resource Viewer" if resource else "Network Viewer" if network else "Service Viewer" if services else "Firewall Viewer", "revision": revision, "target": tools["TARGET"],
        "state": "unsigned evaluation", "flags": os.environ["RUSTFLAGS"],
        "compiler": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
        "sha256": {k: hashlib.sha256(v).hexdigest() for k, v in files.items()},
    }, sort_keys=True, indent=2).encode()
files["SHA256SUMS.txt"] = "".join(
    f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())
).encode()
with zipfile.ZipFile(output, "x") as z:
    for path, data in sorted(files.items()):
        z.writestr(zipfile.ZipInfo(path), data, compress_type=zipfile.ZIP_DEFLATED)
with zipfile.ZipFile(output) as z:
    if z.testzip() or any(z.read(name) != value for name, value in files.items()):
        sys.exit("ZIP verification failed")
print(hashlib.sha256(output.read_bytes()).hexdigest())
