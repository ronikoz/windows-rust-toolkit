from pathlib import Path
import re
import tempfile
import io
import hashlib
import tarfile
import urllib.request

import patch_egfx

root = Path(__file__).resolve().parent / "generated"


def reject_link(path):
    if path.is_symlink() or getattr(path, "is_junction", lambda: False)():
        raise ValueError(f"Unexpected link: {path}")


reject_link(root)
root.mkdir(parents=True, exist_ok=True)


def unpack(stage, name, version, digest):
    package = f"{name}-{version}"
    archive = root / f"{package}.crate"
    reject_link(archive)
    if not archive.exists():
        url = f"https://static.crates.io/crates/{name}/{archive.name}"
        with urllib.request.urlopen(url, timeout=60) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(package)
        with archive.open("xb") as dest:
            dest.write(data)
    else:
        data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(package)
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        for member in tar:
            if not (member.isdir() or member.isfile()):
                raise ValueError(member.name)
            if member.name.split("/")[0] != package:
                raise ValueError(member.name)
            tar.extract(member, stage, filter="data")
    return stage / package


def replace(path, old, new):
    text = path.read_text(encoding="utf8")
    if text.count(old) != 1:
        raise ValueError(path)
    path.write_text(text.replace(old, new), encoding="utf8", newline="\n")


def verify(folder, expected):
    reject_link(folder)
    digest = hashlib.sha256()
    for path in sorted(folder.rglob("*"), key=lambda p: p.as_posix()):
        reject_link(path)
        if path.is_file():
            digest.update(path.relative_to(folder).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    if digest.hexdigest() != expected:
        raise ValueError(f"Unexpected generated files in {folder}")


def prepare(stage):
    card = unpack(stage, "winscard", "0.5.0", "75f3d016e012991e3ce816ad2fe8bae5dc5787879f684792d65d084d86cd41c4")
    dns = unpack(stage, "async-dnssd", "0.5.1", "3d49ffe175ab45bbfd74b548313d9d7cdfff27161a94b007b52eeeb5f9aaa15e")
    replace(card / "Cargo.toml", '[dependencies.iso7816]\nversion = "0.1"',
            '[dependencies.iso7816]\nversion = "=0.2.3"')
    replace(dns / "Cargo.toml", '[dependencies.pin-utils]\nversion = "0.1.0"',
            '[dependencies.pin-project]\nversion = "1"')

    # Preserve structural pinning. RegisterRecord.record remains unpinned.
    count = 0
    for path in (dns / "src").rglob("*.rs"):
        text = path.read_text(encoding="utf8")
        fields = re.findall(r"pin_utils::unsafe_(un)?pinned!\((\w+):", text)
        if not fields:
            continue
        pos = text.rindex("pub struct ", 0, text.index("pin_utils::"))
        head, body = text[:pos], text[pos:]
        for unpinned, field in fields:
            if not unpinned:
                body = body.replace(f"\t{field}:", f"\t#[pin]\n\t{field}:", 1)
            body = body.replace(f".{field}()", f".project().{field}")
            count += 1
        body = re.sub(r"\tpin_utils::unsafe_.*?;\n", "", body)
        path.write_text(head + "#[pin_project::pin_project]\n" + body, encoding="utf8", newline="\n")
    if count != 9:
        raise ValueError(count)

    egfx = unpack(stage, "ironrdp-egfx", "0.6.0", "45a3d81c569943c37648a5dac49efc4a0781689884f5a72cc44d324251f0e74f")
    patch_egfx.patch(egfx, replace)
    expected = {
        egfx: "ae86dea4ad4eb10c3db4fc950912a025bd81508a1d38c1ee46d80f95523d7bed",
        card: "601492911ea41a8f4f32cb866365efcac8a92fc66f984eb147a776de84660ac2",
        dns: "5b00a991164b8e36454773fe1bccf61ea8e5d706090ea10a82ff437ba4c8fad2",
    }

    # Validate all candidates and existing copies before installing any.
    destinations = {folder: root / (folder.name + ("-a16" if folder == egfx else "")) for folder in expected}
    for folder, digest in expected.items():
        verify(folder, digest)
        dest = destinations[folder]
        reject_link(dest)
        if dest.exists():
            verify(dest, digest)
    for folder in expected:
        dest = destinations[folder]
        if not dest.exists():
            folder.rename(dest)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=root) as directory:
        prepare(Path(directory))
