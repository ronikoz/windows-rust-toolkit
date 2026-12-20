"""Exercise the release GUI with two ephemeral russh echo servers and a rejecting RDP fixture."""
import ctypes as c
import json
import runpy
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

gui = runpy.run_path(str(Path(__file__).with_name("test-gui.py")))
ui = gui["ui"]
servers = []
pins = {}
ports = []
result = []


def fixture():
    process = subprocess.Popen([sys.argv[2], "--ignored", "--exact", "ssh_session::tests::gui_echo",
                                "--nocapture"], stdout=subprocess.PIPE, text=True)
    servers.append(process)
    for line in process.stdout:
        if line.startswith("WRT_FIXTURE "):
            _, port, pin = line.split()
            ports.append(int(port))
            pins[int(port)] = pin
            return
    raise AssertionError("Missing SSH fixture")


def decline(listener):
    with listener:
        client, addr = listener.accept()
        with client:
            client.settimeout(7)
            assert addr[0] == "127.0.0.1"
            data = client.recv(4096)
            assert data.startswith(b"\x03\x00") and b"synthetic" not in data
            client.sendall(bytes([3,0,0,19,14,208,0,0,0,0,0,2,0,8,0,1,0,0,0]))
            assert client.recv(4096) == b""
            result.append("closed")


def exercise(click, field, tree, drag):
    h = click.parent
    control = click.control
    ui.GetLastActivePopup.argtypes = [c.c_void_p]
    ui.GetLastActivePopup.restype = c.c_void_p

    def wait(predicate):
        for _ in range(160):
            if predicate():
                return
            time.sleep(.04)
        raise AssertionError((field(20),field(22),field(135)))

    def confirm(index, action):
        assert ui.PostMessageW(c.c_void_p(h), 0x111, action, 0)
        wait(lambda: ui.GetLastActivePopup(h) not in (None,h))
        popup = ui.GetLastActivePopup(h)
        # Only confirm the exact loopback destination in this test's own dialog.
        message = ui.GetDlgItem(popup, 65535)
        buf = c.create_unicode_buffer(2048)
        gui["send"](message,13,len(buf),c.addressof(buf))
        assert "127.0.0.1:" + str(ports[index]) in buf.value, buf.value
        if index == 0 and action == 165:
            assert "saved Windows credential" in buf.value
        gui["send"](ui.GetDlgItem(popup,6),0xf5)

    def start(index):
        assert field(113) == "127.0.0.1" and int(field(114)) == ports[index]
        assert field(135) == "Connect"
        click(135)
        field(162, "fixture")
        field(163, "synthetic")
        if index < 2:
            field(164, pins[ports[index]])
        if index == 0:
            confirm(index,181)
            wait(lambda: "Password saved" in field(20))
            assert gui["send"](control(163),14) == 0
        confirm(index,165)
        if index < 2:
            wait(lambda: field(135) == "Disconnect")
        else:
            wait(lambda: field(135) == "Connect" and any(t in field(20) for t in ["NLA","X.224"]))

    start(0)
    tree(2)
    start(1)
    click(132)
    assert "Node A" in field(131)
    gui["send"](h,0x111,131,control(131))
    assert "Node A" in field(130) and "Node B" in field(131)
    assert field(135) == "Disconnect"
    pane = c.c_void_p(control(130))
    for msg,w,l in [(513,1,200<<16|60),(514,0,200<<16|60),(258,ord("Z"),1)]:
        assert ui.PostMessageW(pane,msg,w,l)
    time.sleep(.4)
    # Keep both SSH transports open while the third tab negotiates RDP.
    tree(3)
    assert "Node C" in field(130) and "Node B" in field(131)
    start(2)
    assert any(reason in field(130) for reason in ("NLA", "X.224")), "Missing failure in RDP pane"
    assert "Node B" in field(131)
    gui["send"](h,0x111,131,control(131))
    assert "Node B" in field(130) and "Node C" in field(131)
    assert any(reason in field(131) and reason not in field(130) for reason in ("NLA", "X.224"))
    assert field(135) == "Disconnect"
    # A character queued against the shared canvas must not go to B without focus.
    assert ui.PostMessageW(pane,258,ord("Z"),1)
    time.sleep(.15)
    click(135)
    click(140)
    assert "Node A" in field(130) and field(135) == "Disconnect"
    click(135)
    click(135)
    field(162, "fixture")
    field(164, pins[ports[0]])
    confirm(0,182)
    wait(lambda: "password removed" in field(20))
    click(106)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions required")
    try:
        fixture()
        fixture()
        listener = socket.socket()
        listener.bind(("127.0.0.1",0))
        listener.listen(1)
        listener.settimeout(25)
        ports.append(listener.getsockname()[1])
        reject = threading.Thread(target=decline, args=(listener,),daemon=True)
        reject.start()
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "WindowsRustToolkit/RemoteManager/profiles.json"
            path.parent.mkdir(parents=True)
            entries = [dict(name="Node "+chr(65+i),folder="Lab",protocol="rdp" if i==2 else "ssh",
                            port=port,host="127.0.0.1",production=False) for i,port in enumerate(ports)]
            path.write_text(json.dumps(dict(version=1,connections=entries)),encoding="utf8")
            gui["run"](Path(d),[],exercise)
            assert "synthetic" not in path.read_text()
        reject.join(3)
        assert result == ["closed"]
        for i,server in enumerate(servers):
            log = server.communicate(timeout=5)[0]
            assert server.returncode == 0 and ("WRT_INPUT_OK" in log) == (i==0), log
        print("Two embedded SSH logins, split swap, isolated keyboard input, RDP downgrade rejection beside SSH, session survival and disconnect passed")
    finally:
        for proc in servers:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
