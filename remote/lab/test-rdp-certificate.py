"""Synthetic RDP TLS peer only. Never trust a host or install a certificate."""
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time

if not __debug__:
    raise RuntimeError("Assertions required")
gui = runpy.run_path(str(Path(__file__).with_name("test-gui.py")))
ui, send = gui["ui"], gui["send"]
ui.GetLastActivePopup.argtypes = [c.c_void_p]
ui.GetLastActivePopup.restype = c.c_void_p


def wait(fn):
    for _ in range(250):
        if value := fn():
            return value
        time.sleep(.04)
    raise AssertionError("Timed out waiting for test window")


def trial(root, name, approve):
    key, cert = root / "test.key", root / "cert.pem"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-days", "1", "-subj", "/CN=" + name, "-addext", "subjectAltName=DNS:" + name,
                    "-addext", "extendedKeyUsage=serverAuth", "-addext", "basicConstraints=CA:FALSE",
                    "-keyout", key, "-out", cert], check=True, stderr=subprocess.PIPE)
    digest = hashlib.sha256(ssl.PEM_cert_to_DER_cert(cert.read_text())).digest().hex(":").upper()
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    outcomes = []

    def peer():
        conn, _ = listener.accept()
        with conn:
            conn.settimeout(12)
            with conn.makefile('rb', buffering=4) as raw:
                header = raw.read(4)
            size = int.from_bytes(header[2:], "big")
            assert header[:2] == b"\x03\x00" and size > 4
            with conn.makefile('rb') as raw:
                assert len(raw.read(size - 4)) == size - 4
            conn.sendall(bytes([3,0,0,19,14,208,0,0,0,0,0,2,0,8,0,2,0,0,0]))
            try:
                with ctx.wrap_socket(conn, server_side=True) as tls:
                    assert tls.recv(1) == b"\x30"  # CredSSP request starts only after approval
                    outcomes.append("accepted")
            except ssl.SSLError:
                outcomes.append("rejected")

    def exercise(click, field, tree, drag):
        h = click.parent

        def dialog(expected):
            popup = ui.GetLastActivePopup(h)
            if not popup or popup == h:
                return
            text = c.create_unicode_buffer(4096)
            send(ui.GetDlgItem(popup, 65535), 13, len(text), c.addressof(text))
            if expected in text.value:
                return popup, text.value

        click(135)
        for control, choices in [
            (169, ["Auto size", "720p", "900p", "1080p", "1440p 150%", "4K 200%"]),
            (170, ["Auto color", "16 bit", "24 bit", "32 bit"]),
            (171, ["Auto FPS", "15 FPS", "24 FPS", "30 FPS", "60 FPS"]),
        ]:
            for choice in choices:
                assert field(control) == choice, (control, field(control))
                click(control)
            assert field(control) == choices[0]
        if approve:
            for control in (169, 170, 171):
                click(control)
        field(162, "fixture")
        field(163, "synthetic")
        assert ui.PostMessageW(c.c_void_p(h), 0x111, 165, 0)
        popup, _ = wait(lambda: dialog("localhost:" + str(port)))
        send(ui.GetDlgItem(popup, 6), 0xf5)
        popup, message = wait(lambda: dialog("SHA-256 fingerprint"))
        assert digest in message.replace("\r", "").replace("\n", ":")
        assert name in message and "synthetic" not in message
        if approve is None:
            assert "blocked" in message and not ui.GetDlgItem(popup, 6), message
            assert ui.PostMessageW(c.c_void_p(popup), 0x10, 0, 0)
        else:
            assert "connection only" in message, message
            button = 6 if approve else 7
            send(ui.GetDlgItem(popup, button), 0xf5)
        wait(lambda: field(135) == "Connect")

    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
        listener.settimeout(15)
        listener.listen(1)
        path = root / "WindowsRustToolkit/RemoteManager/profiles.json"
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_text(json.dumps(dict(version=1, connections=[dict(
            name="Test", folder="Lab", protocol="rdp", host="localhost", port=port, production=False)])))
        worker = threading.Thread(target=peer, daemon=True)
        worker.start()
        gui["run"](root, [], exercise)
        worker.join(5)
        assert outcomes == ["accepted" if approve else "rejected"], outcomes
        print(name, approve, outcomes)


with tempfile.TemporaryDirectory() as path:
    trial(Path(path), "localhost", False)
    trial(Path(path), "localhost", True)
    trial(Path(path), "wrong.invalid", None)
