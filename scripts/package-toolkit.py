"""Combine five verified same-revision archives. Never execute or extract input files."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import zipfile

TOOLS = {
    "resource": {"resource-viewer.exe", "resource-snapshot.exe"},
    "event": {"event-viewer.exe", "event-viewer-poc.exe"},
    "firewall": {"firewall-viewer.exe"},
    "service": {"service-viewer.exe", "service-snapshot.exe"},
    "network": {"network-viewer.exe", "network-snapshot.exe"},
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    for tool in TOOLS:
        parser.add_argument("--" + tool, type=Path, required=True)
    args = parser.parse_args()
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    files = {"START-HERE.txt": Path("docs/TOOLKIT.txt").read_bytes()}
    for tool, expected in TOOLS.items():
        with zipfile.ZipFile(getattr(args, tool)) as source:
            manifest = json.loads(source.read("manifest.json"))
            names = source.namelist()
            permitted = set(manifest["sha256"]) | {"manifest.json"}
            if tool != "event":
                permitted.add("SHA256SUMS.txt")
            if manifest["revision"] != revision or set(names) != permitted:
                raise ValueError(f"Unexpected revision or files in {tool}")
            if len(names) != len(set(n.casefold() for n in names)):
                raise ValueError(f"Duplicate members in {tool}")
            if {n for n in names if n.lower().endswith(".exe")} != expected:
                raise ValueError(f"Unexpected binary list in {tool}")
            for name in names:
                if any(p in ("", ".", "..") for p in name.split("/")) or any(
                    ch in name for ch in "\\:"
                ):
                    raise ValueError("Invalid archive path")
                data = source.read(name)
                if name in manifest["sha256"] and digest(data) != manifest["sha256"][name]:
                    raise ValueError(f"Invalid checksum in {tool}")
                if name == "SHA256SUMS.txt":
                    continue
                if name in expected:
                    if name.endswith("-viewer.exe") and b"gdiScaling" not in data:
                        raise ValueError(f"Missing GDI scaling manifest in {name}")
                    files[name] = data
                elif name in ("LICENSE-MIT", "LICENSE-APACHE") or name.startswith("notices/"):
                    if files.setdefault(name, data) != data:
                        raise ValueError("Conflicting license files")
                elif name in ("manifest.json", "inventory.json", "START-HERE.txt"):
                    files[f"reference/{tool}/{name}"] = data
                else:
                    raise ValueError(f"Unexpected file in {tool}")
    files["manifest.json"] = json.dumps({
        "revision": revision,
        "state": "Unsigned Windows x64 evaluation",
        "sha256": {name: digest(data) for name, data in files.items()},
    }, indent=2, sort_keys=True).encode()
    with zipfile.ZipFile(args.output, "x") as archive:
        for name, data in sorted(files.items()):
            archive.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)
    with zipfile.ZipFile(args.output) as archive:
        if archive.testzip() or any(archive.read(n) != d for n, d in files.items()):
            raise ValueError("Combined archive verification failed")
    print(digest(args.output.read_bytes()))


if __name__ == "__main__":
    main()
