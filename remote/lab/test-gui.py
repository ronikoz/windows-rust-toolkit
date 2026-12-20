"""Windows GUI smoke test using synthetic LOCALAPPDATA.
Pass --uia after the embedded executable to verify login with comtypes.
"""
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ui = c.WinDLL("user32", use_last_error=True)
ui.GetDlgItem.argtypes = [w.HWND, c.c_int]
ui.GetDlgItem.restype = w.HWND
ui.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
ui.GetClassNameW.argtypes = [w.HWND, w.LPWSTR, c.c_int]
ui.SendMessageTimeoutW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM,
                                   w.UINT, w.UINT, c.POINTER(c.c_size_t)]
callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)


def send(hwnd, msg, a=0, b=0):
    result = c.c_size_t()
    if not hwnd or not ui.SendMessageTimeoutW(hwnd, msg, a, b, 2, 2500, c.byref(result)):
        raise RuntimeError(f"Missing control or timeout for message {msg}")
    return result.value


def run(root, args, check):
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = 4 if args or (check is edit and "--uia" in sys.argv) else 0
    env = dict(os.environ, LOCALAPPDATA=str(root))
    # Exercise shipped defaults without inheriting lab overrides or metrics output.
    for key in ("WRT_RDP_GFX", "WRT_RDP_GPU_COLOR", "WRT_RDP_UDP", "WRT_RDP_METRICS"):
        env.pop(key, None)
    p = subprocess.Popen([sys.argv[1], *args], env=env,
                         startupinfo=startup)
    found = []

    @callback
    def find(hwnd, _):
        pid = w.DWORD()
        ui.GetWindowThreadProcessId(hwnd, c.byref(pid))
        if pid.value == p.pid:
            name = c.create_unicode_buffer(128)
            ui.GetClassNameW(hwnd, name, len(name))
            if name.value == "WrtRemoteProfiles" and ui.GetDlgItem(hwnd, 108):
                found.append(hwnd)
        return True

    try:
        for _ in range(100):
            ui.EnumWindows(find, 0)
            if found:
                break
            time.sleep(.05)
        if not found:
            raise RuntimeError("Window not ready")
        h = found[0]
        def control(i):
            return ui.GetDlgItem(h, i)
        def click(i):
            send(control(i), 0xF5)  # BM_CLICK
        def field(i, value=None):
            buf = c.create_unicode_buffer(2048 if value is None else value)
            if value is None:
                send(control(i), 13, len(buf), c.addressof(buf))
            else:
                send(control(i), 12, 0, c.addressof(buf))
            return buf.value
        def tree(index=None):
            if index is not None:
                assert send(control(102), 0x186, index) == index
                send(h, 0x111, (1 << 16) | 102, control(102))
            return send(control(102), 0x18B)
        def drag(source, target, row=None, *, expected=None):
            if target is None:
                assert ui.PostMessageW(c.c_void_p(h), 0x111, 135, 0)
                ui.GetLastActivePopup.argtypes = [w.HWND]
                ui.GetLastActivePopup.restype = w.HWND
                for _ in range(60):
                    popup = ui.GetLastActivePopup(h)
                    if popup and popup != h and ui.GetDlgItem(popup, 7):
                        send(ui.GetDlgItem(popup, 7), 0xf5)
                        return
                    time.sleep(.03)
                raise AssertionError("Missing confirmation")
            y = 12
            if row is not None:
                # Selection can scroll the source offscreen on small desktops.
                assert send(control(102), 0x197, row) == 0  # LB_SETTOPINDEX
                y += (row - send(control(102), 0x18e)) * send(control(102), 0x1a1)
                assert y > 0
            src = control(source)
            point = w.POINT(12, 12)
            ui.MapWindowPoints(c.c_void_p(control(target)), c.c_void_p(src), c.byref(point), 1)
            end = (point.x & 65535) | ((point.y & 65535) << 16)
            for msg, flags, pos in [(513, 1, 12 | (y << 16)), (512, 1, end), (514, 0, end)]:
                assert ui.PostMessageW(c.c_void_p(src), msg, flags, pos)
            # PostMessage queues input. A synchronous field read can overtake it
            # on a busy runner. Observe the result without repeating the drag.
            assert expected
            deadline = time.monotonic() + 4
            while expected not in field(target):
                if time.monotonic() >= deadline:
                    raise AssertionError(f"Drag {source} to {target} did not show {expected}")
                time.sleep(.03)
        click.parent = h
        click.control = control
        check(click, field, tree, drag)
        send(h, 16)
        if p.wait(timeout=5):
            raise RuntimeError("Window failed on exit")
    finally:
        if p.poll() is None:
            p.kill()
            p.wait()


def demo(click, field, tree, drag):
    assert field(21) == "7 of 7 profiles" and tree() == 11
    assert "Design Studio" in field(130)
    click(133)
    click(134)
    assert field(21) == "1 of 7 profiles"
    click(134)
    click(132)
    assert "Core Gateway" in field(131)
    click(184)
    assert not shown(click,102) and shown(click,184)
    assert "Core Gateway" in field(131) and "Design Studio" in field(130)
    click(184)
    assert shown(click,102) and "Core Gateway" in field(131)
    click(174)
    assert "Core Gateway" in field(130) and "Design Studio" in field(131)
    click(174)
    assert "Design Studio" in field(130)
    drag(102, 131, 1, expected="Build Server")
    click(132)
    drag(140, 141, expected="Design Studio")
    drag(141, 140, expected="Design Studio")
    assert tree(0) == 8 and tree(0) == 11
    click(141)
    assert "Core Gateway" in field(130) and "Production" in field(130)
    click(109)
    assert "host key" in field(23) and "Advanced" in field(130)
    click(123)
    assert field(21) == "2 of 7 profiles"
    click(120)
    field(101, "db8   SSH")
    assert field(21) == "1 of 7 profiles"
    assert ui.PostMessageW(c.c_void_p(click.control(101)), 256, 27, 0)
    for _ in range(50):
        if not field(101):
            break
        time.sleep(.02)
    assert field(21) == "7 of 7 profiles"
    field(101, "db8")
    assert field(21) == "1 of 7 profiles" and "Core Gateway" in field(130)
    tree(2)
    assert "Console" in field(130) and "22" in field(130)
    click(160)
    assert "Design Studio" in field(130)
    click(104)
    field(111, "Demo changed")
    click(141)
    click(150)
    assert field(111) == "Demo changed"
    click(105)
    assert "Demo changed" in field(130)
    click(150)
    assert "Core Gateway" in field(130)
    for _ in range(3):
        click(150)
    assert field(22) == "Choose a profile"


def compact_editor(click, profile=False, *, login=False):
    # Match the app's per-monitor coordinates even under a DPI-unaware Python host.
    awareness = ui.SetThreadDpiAwarenessContext
    awareness.argtypes = [w.HANDLE]
    awareness.restype = w.HANDLE
    previous = awareness(-4)
    assert previous
    try:
        h = w.HWND(click.parent)
        displays = []
        monitor_callback = c.WINFUNCTYPE(w.BOOL, w.HANDLE, w.HDC, c.POINTER(w.RECT), w.LPARAM)

        @monitor_callback
        def collect(monitor, dc, area, data):
            displays.append((monitor, w.RECT.from_buffer_copy(area.contents)))
            return True

        assert ui.EnumDisplayMonitors(None, None, collect, 0) and displays
        ui.MonitorFromWindow.restype = w.HANDLE
        shcore = c.WinDLL("shcore")
        # Move the synthetic editor across actual displays, then return to the first.
        for monitor, rect in displays + (displays[:1] if len(displays) > 1 else []):
            x, y = w.UINT(), w.UINT()
            assert shcore.GetDpiForMonitor(w.HANDLE(monitor), 0, c.byref(x), c.byref(y)) == 0
            width, height = round(900 * x.value / 96), round(620 * y.value / 96)
            assert ui.SetWindowPos(h, None, (rect.left + rect.right - width) // 2,
                                   (rect.top + rect.bottom - height) // 2, width, height, 0x14)
            assert ui.MonitorFromWindow(h, 0) == monitor
            assert ui.GetDpiForWindow(h) == x.value
            check_bounds(click, profile, login)
        print(f"Layout passed on {len(displays)} display(s)")
    finally:
        awareness(previous)


def check_bounds(click, profile, login):
    h = w.HWND(click.parent)
    ui.GetDpiForWindow.argtypes = [w.HWND]
    dpi = ui.GetDpiForWindow(h)
    assert dpi
    assert ui.SetWindowPos(h, None, 0, 0, round(900 * dpi / 96),
                           round(620 * dpi / 96), 0x16)  # keep position, Z order and activation

    def bounds(i):
        rect = w.RECT()
        assert ui.GetWindowRect(w.HWND(click.control(i)), c.byref(rect))
        assert rect.bottom > rect.top and rect.right > rect.left
        return rect

    window = w.RECT()
    assert ui.GetWindowRect(h, c.byref(window))
    assert window.bottom - window.top <= round(620 * dpi / 96) + 1
    if login:
        assert bounds(163).bottom <= bounds(168).top
        assert bounds(163).right <= bounds(181).left < bounds(181).right <= bounds(182).left
        assert bounds(168).bottom <= min(bounds(i).top for i in (169, 170, 171))
        for left, right in ((169, 170), (170, 171), (177, 178)):
            assert bounds(left).right <= bounds(right).left, (left, right)
        assert max(bounds(i).bottom for i in (169, 170, 171)) <= min(
            bounds(i).top for i in (177, 178))
        assert max(bounds(i).bottom for i in (177, 178)) <= bounds(165).top
        return
    if profile:
        assert bounds(111).bottom <= bounds(5).top
        assert bounds(112).right <= bounds(176).left
        assert bounds(176).bottom <= bounds(6).top
        assert bounds(113).bottom <= bounds(8).top
        assert bounds(115).bottom <= bounds(23).top
    else:
        assert bounds(26).bottom <= bounds(5).top
        assert bounds(112).bottom <= bounds(23).top
    assert bounds(23).bottom <= bounds(105).top
    assert bounds(105).bottom <= bounds(20).top


def cancel_picker(click, field):
    class ThreadInfo(c.Structure):
        _fields_ = [("size", w.DWORD), ("flags", w.DWORD),
                    ("windows", w.HWND * 6), ("caret", w.RECT)]

    info = ThreadInfo()
    info.size = c.sizeof(info)
    h = w.HWND(click.parent)
    thread = ui.GetWindowThreadProcessId(h, None)
    assert thread and "F4" in field(176)
    assert ui.PostMessageW(w.HWND(click.control(112)), 0x100, 0x73, 0)  # F4
    for _ in range(100):
        if ui.GetGUIThreadInfo(thread, c.byref(info)) and info.flags & 4:  # GUI_INMENUMODE
            break
        time.sleep(.02)
    else:
        raise AssertionError("Folder menu did not open")
    send(h, 0x1F)  # WM_CANCELMODE
    for _ in range(100):
        if ui.GetGUIThreadInfo(thread, c.byref(info)) and not info.flags & 4:
            break
        time.sleep(.02)
    else:
        raise AssertionError("Folder menu did not close")
    assert field(112) == "Sites/North"


def groups(click, field, tree, drag):
    click(175)
    compact_editor(click)
    field(112, "Lab//invalid")
    click(105)
    assert "levels" in field(20)
    field(112, "Sites/North")
    click(105)
    assert tree() == 2 and "created" in field(20)
    click(183)
    assert field(112) == "Sites/North/"
    click(106)
    click(103)
    assert field(112) == "Sites/North"
    compact_editor(click, profile=True)
    cancel_picker(click, field)
    field(111, "First")
    field(113, "first.example.invalid")
    click(105)
    click(175)
    field(112, "sites/north")
    click(105)
    assert "already exists" in field(20)
    click(106)
    click(175)
    field(112, "Sites/South")
    click(105)
    assert tree() == 4
    click(103)
    assert field(112) == "Sites/South"
    field(111, "Second")
    field(113, "second.example.invalid")
    click(105)
    click(175)
    field(112, "Archive")
    click(105)
    assert tree() == 6


def reload_groups(click, field, tree, drag):
    assert tree() == 6
    assert tree(1) == 2 and tree(1) == 6
    tree(3)
    click(104)
    field(112, "Sites/South")
    click(105)
    assert tree() == 6 and "Sites/South" in field(130)


def create(click, field, tree, drag):
    # Embedded builds reserve 170/171 for color and FPS during sign-in.
    buttons = (179, 180) if click.control(165) else (170, 171)
    for button, protocol in zip(buttons, ("RDP", "SSH")):
        click(button)
        assert field(115) == protocol and not field(113)
        click(106)
    click(103)
    field(111, "Test")
    field(113, "user@host")
    click(105)
    assert "hostname" in field(20)
    field(113, "2001:db8::a")
    field(114, "65536")
    click(105)
    assert "65535" in field(20)
    field(114, "")
    click(115)
    click(116)
    click(105)
    assert field(114) == "22" and field(24) == "PRODUCTION"


    click(133)


def shown(click, control_id):
    # IsWindowVisible would also test the hidden synthetic parent.
    hwnd = click.control(control_id)
    assert hwnd, f"Missing control {control_id}"
    return bool(ui.GetWindowLongW(w.HWND(hwnd), -16) & 0x10000000)  # WS_VISIBLE


RDP_OPTIONS = {
    169: ("Auto size", "720p", "900p", "1080p", "1440p 150%", "4K 200%"),
    170: ("Auto color", "16 bit", "24 bit", "32 bit"),
    171: ("Auto FPS", "15 FPS", "24 FPS", "30 FPS", "60 FPS"),
    177: ("Classic", "Auto GPU", "Direct GPU"),
    178: ("Auto", "TCP", "UDP"),
}


def rdp_login(click, field, tree, drag):
    if not click.control(165):
        return  # External-client build has no embedded sign-in page.
    assert field(135) == "Connect"
    assert field(115) == "RDP"
    click(135)
    for i in RDP_OPTIONS:
        assert shown(click, i), f"Hidden RDP control {i}"
        assert ui.GetWindowLongW(w.HWND(click.control(i)), -16) & 0x10000, f"No tab stop {i}"
    assert "Sign in" in field(22) and not shown(click, 164)
    defaults = {i: labels[0] for i, labels in RDP_OPTIONS.items()}

    def verify(expected):
        for i, value in expected.items():
            assert shown(click, i), f"Hidden RDP control {i}"
            label = field(i)
            if i in (177, 178):
                prefix = "Acceleration" if i == 177 else "Transport"
                assert label.startswith(prefix) and label.endswith(" " + value), (i, label, value)
            else:
                assert label == value, (i, label, value)
        assert shown(click, 168), "Hidden display hint"
        hint = field(168)
        if expected[177] == "Direct GPU":
            assert "Experimental Direct GPU" in hint and "Single desktop only" in hint, hint
            assert "Auto fallback" in hint and "Full frames only" not in hint, hint
        else:
            assert "Auto fallback" not in hint, hint

    verify(defaults)
    compact_editor(click, login=True)
    for i, labels in RDP_OPTIONS.items():
        for value in (*labels[1:], labels[0]):
            click(i)
            verify({**defaults, i: value})

    # Auto size and fixed resolutions must retain Direct GPU and its warning.
    click(177)
    click(177)
    for size in (*RDP_OPTIONS[169][1:], "Auto size"):
        click(169)
        verify({**defaults, 169: size, 177: "Direct GPU"})
    click(177)
    verify(defaults)

    # Lower color depth disables GPU. Enabling it again selects 32 bit.
    click(170)
    click(177)
    verify({**defaults, 170: "32 bit", 177: "Auto GPU"})
    click(177)
    click(170)  # 32 bit -> Auto color
    click(170)  # Auto color -> 16 bit
    verify({**defaults, 170: "16 bit"})
    for i in (169, 171, 177, 177, 178, 178):
        click(i)
    verify({169: "720p", 170: "32 bit", 171: "15 FPS", 177: "Direct GPU", 178: "UDP"})
    field(162, "fixture")
    field(163, "synthetic")
    assert send(click.control(163), 14) == len("synthetic")  # WM_GETTEXTLENGTH only
    click(106)
    assert not field(162) and send(click.control(163), 14) == 0
    assert all(not shown(click, i) for i in RDP_OPTIONS)
    click(135)
    verify(defaults)
    click(106)
    print("RDP size cycling with Direct GPU, transport, color compatibility and cancel/reset passed")


def check_login_accessibility(click):
    import comtypes.client
    uia = comtypes.client.GetModule("UIAutomationCore.dll")
    automation = comtypes.client.CreateObject(uia.CUIAutomation, interface=uia.IUIAutomation)
    for control_id, expected in [(162, "Username"), (163, "Password"), (164, "SSH host key fingerprint")]:
        element = automation.ElementFromHandle(click.control(control_id))
        name = element.CurrentName or ""
        protected = bool(element.CurrentIsPassword)
        print(f"UIA {control_id} {name!r} IsPassword={protected}")
        assert element.CurrentControlType == uia.UIA_EditControlTypeId
        assert name.startswith(expected), (control_id, expected, name)
        assert protected == (control_id == 163)
        assert element.CurrentIsKeyboardFocusable and not element.CurrentIsOffscreen


def edit(click, field, tree, drag):
    assert "Starred" in field(133)
    if field(135) == "Connect":
        click(135)
        assert "Sign in" in field(22)
        assert shown(click, 164)
        assert all(not shown(click, i) for i in RDP_OPTIONS)
        if "--uia" in sys.argv:
            check_login_accessibility(click)
        field(162, "fixture")
        field(163, "synthetic")
        click(165)
        assert "SHA256" in field(20)
        click(106)
        assert field(135) == "Connect"
    else:
        assert "--uia" not in sys.argv, "Login UIA requires the embedded build"
        drag(135, None)
    assert "Client started" not in field(20)
    assert field(111) == "Test"
    click(104)
    field(111, "New name")
    click(105)
    assert field(111) == "New name"
    click(104)
    data = json.loads(path.read_bytes())
    data["connections"][0]["name"] = "Concurrent edit"
    path.write_text(json.dumps(data), encoding="utf8")
    field(111, "Stale")
    click(105)
    assert "changed on disk" in field(20)
    click(106)
    click(108)
    assert field(111) == "Concurrent edit"


def imported(click, field, tree, drag):
    assert field(113) == "server.example.invalid" and field(114) == "3391"
    assert field(115) == "RDP" and field(112) == "Imported"
    assert not path.exists()
    click(106)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        path = root / "WindowsRustToolkit/RemoteManager/profiles.json"
        run(root, ["--demo"], demo)
        assert not path.exists()
        source = root / "sample.rdp"
        source.write_text("full address:s:server.example.invalid:3391\nusername:s:discard\n", encoding="utf-16")
        run(root, [str(source)], imported)
        assert not path.exists()
        (root / "groups").mkdir()
        run(root / "groups", [], groups)
        run(root / "groups", [], reload_groups)
        run(root / "groups", [], rdp_login)
        grouped = json.loads((root / "groups" / path.relative_to(root)).read_bytes())
        assert grouped["folders"] == ["Sites/North", "Sites/South", "Archive"]
        assert [entry["folder"] for entry in grouped["connections"]] == ["Sites/South"] * 2
        run(root, [], create)
        assert json.loads(path.read_bytes())["connections"][0]["protocol"] == "ssh"
        run(root, [], edit)
        assert json.loads(path.with_name("previous.json").read_bytes())["connections"][0]["name"] == "Test"
    print("GUI folders, reload, grouping, drag, split, favorites, launch cancellation, demo, filters, validation, save, reload, backup and stale edit checks passed")
