"""Inventory all locked packages and check cached Windows crate archives. Python 3.11+."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
CACHE = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
TARGET = "x86_64-pc-windows-msvc"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def inventory(project):
    folder = ROOT / project
    raw = (folder / "Cargo.lock").read_bytes()
    packages = tomllib.loads(raw.decode())["package"]
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
        "--all-features", "--filter-platform", TARGET
    ], cwd=folder))
    windows = {(p["name"], p["version"]): p for p in metadata["packages"]}
    root = next(p for p in metadata["packages"] if p["id"] == metadata["resolve"]["root"])
    entries = []
    for package in packages:
        name, version = package["name"], package["version"]
        if "source" not in package:
            if (name, version) != (root["name"], root["version"]):
                raise ValueError("Unexpected local dependency")
            continue
        if package["source"] != REGISTRY:
            raise ValueError(f"Review source for {name}")
        item = {"name": name, "version": version, "sha256": package["checksum"]}
        if (name, version) in windows:
            p = windows[name, version]
            archive = CACHE / Path(p["manifest_path"]).parents[1].name / f"{name}-{version}.crate"
            if hashlib.sha256(archive.read_bytes()).hexdigest() != item["sha256"]:
                raise ValueError(f"Checksum mismatch for {name} {version}")
            item["windows_license"] = p["license"]
            item["build_script"] = any("custom-build" in t["kind"] for t in p["targets"])
            item["proc_macro"] = any("proc-macro" in t["kind"] for t in p["targets"])
        entries.append(item)
    return {"lock_sha256": hashlib.sha256(raw).hexdigest(), "crates": entries}


if __name__ == "__main__":
    print(json.dumps({p: inventory(p) for p in (".", "firewall", "services", "network", "bench", "experiments/gpui")},
                     sort_keys=True, indent=2))
