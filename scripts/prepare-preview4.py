"""Prepare isolated synthetic viewer sources for UI benchmarks on Windows."""
from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
if len(sys.argv) != 2:
    sys.exit("Pass a new directory outside the repository.")
dest = Path(sys.argv[1]).resolve()
if dest.is_relative_to(root):
    sys.exit("Use a directory outside the repository.")
dest.mkdir(parents=True, exist_ok=False)
for name in ("", "network", "services", "resource", "firewall"):
    project = root / name
    shutil.copytree(project / "src", dest / name / "src")
    for item in ("Cargo.lock", "Cargo.toml", "build.rs", "viewer.manifest"):
        if (project / item).is_file():
            shutil.copy(project / item, dest / name / item)
patch = root / "scripts" / "preview4-fixtures.patch"
subprocess.run(["git", "apply", "--whitespace=nowarn", str(patch)], cwd=dest, check=True)
print("Synthetic data only. Never distribute these builds.")
