"""Windows x64 Preview 4 timing harness. Supply trusted Atlas fixture builds only.

JSON lines on stdout. Times include synchronous redraw of all children, excluding
DWM scanout. An advancing property proves presentation, not hardware acceleration.
"""
import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time
import uuid

H, D, S = w.HANDLE, w.DWORD, w.LPCWSTR
user = c.WinDLL("user32", use_last_error=True)
kernel = c.WinDLL("kernel32", use_last_error=True)


def api(lib, name, result, *args):
    fn = getattr(lib, name)
    fn.argtypes, fn.restype = args, result
    return fn


def check(value):
    if not value:
        raise c.WinError(c.get_last_error())
    return value


class Startup(c.Structure):
    _fields_ = [("cb", D), ("reserved", H), ("desktop", S), ("title", H),
                ("options", D * 8), ("show", w.WORD), ("size", w.WORD),
                ("handles", H * 4)]


class Process(c.Structure):
    _fields_ = [("process", H), ("thread", H), ("pid", D), ("tid", D)]


create = api(kernel, "CreateProcessW", w.BOOL, S, w.LPWSTR, H, H, w.BOOL,
             D, H, S, c.POINTER(Startup), c.POINTER(Process))
close = api(kernel, "CloseHandle", w.BOOL, H)
wait = api(kernel, "WaitForSingleObject", D, H, D)
terminate = api(kernel, "TerminateProcess", w.BOOL, H, D)
find = api(user, "FindWindowW", H, S, S)
owner = api(user, "GetWindowThreadProcessId", D, H, c.POINTER(D))
visible = api(user, "IsWindowVisible", w.BOOL, H)
child = api(user, "GetDlgItem", H, H, c.c_int)
prop = api(user, "GetPropW", H, H, S)
rect = api(user, "GetWindowRect", w.BOOL, H, c.POINTER(w.RECT))
position = api(user, "SetWindowPos", w.BOOL, H, H, *([c.c_int] * 4), D)
redraw = api(user, "RedrawWindow", w.BOOL, H, H, H, D)
post = api(user, "PostMessageW", w.BOOL, H, D, w.WPARAM, w.LPARAM)
message = api(user, "SendMessageTimeoutW", c.c_ssize_t, H, D, w.WPARAM,
              w.LPARAM, D, D, c.POINTER(c.c_size_t))

# Toggle control, embedded fixture marker. Reject ordinary viewer builds.
APPS = {
    "resource": (15, b"AtlasSync.exe"),
    "network": (15, b"AtlasQueue.exe"),
    "service": (15, b"Meridian Reports"),
    "firewall": (14, b"Legacy connector"),
    "event": (51, b"Atlas Sync"),
    "remote": (184, None),
}


def send(hwnd, msg, arg=0):
    result = c.c_size_t()
    if not hwnd or not message(hwnd, msg, arg, 0, 2, 3000, c.byref(result)):
        raise RuntimeError(f"missing control or message {msg:#x} failed")
    return result.value


def launch(path, desktop, temp, gpu, remote):
    env = {k: v for k, v in os.environ.items() if not k.startswith("WRT_")}
    env.update(LOCALAPPDATA=temp, APPDATA=temp)
    if gpu:
        env["WRT_GPU_UI"] = "1"
    block = c.create_unicode_buffer("".join(f"{k}={v}\0" for k, v in sorted(env.items())))
    args = [str(path)] + (["--demo"] if remote else [])
    command = c.create_unicode_buffer(subprocess.list2cmdline(args))
    info = Startup(cb=c.sizeof(Startup), desktop=desktop)
    proc = Process()
    check(create(str(path), command, None, None, False, 0x08000400, block,
                 temp, c.byref(info), c.byref(proc)))
    close(proc.thread)
    return proc


def until(proc, test, label):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if wait(proc.process, 0) != 258:
            raise RuntimeError("app exited during " + label)
        value = test()
        if value:
            return value
        time.sleep(.05)
    raise TimeoutError(label)


def measure(h, app, args, record):
    remote = app == "remote"
    table = check(child(h, 102 if remote else 30))
    toggle = check(child(h, APPS[app][0]))

    def state():
        if remote:
            return bool(visible(table))
        bounds = w.RECT()
        check(rect(table, c.byref(bounds)))
        return bounds.left

    def frames():
        return prop(h, "WRT.GpuFrames") or 0

    initial = state()
    if remote and not initial:
        raise RuntimeError("remote library initially hidden")
    for action in ("redraw", "toggle"):
        times = []
        previous = frames()
        for i in range(args.warmup + args.samples):
            if i == args.warmup:
                baseline = previous = frames()
                advancing = 0
            start = time.perf_counter_ns()
            if action == "toggle":
                send(toggle, 0xF5)  # BM_CLICK
            check(redraw(h, None, None, 0x185))  # INVALIDATE|ERASE|ALLCHILDREN|UPDATENOW
            elapsed = (time.perf_counter_ns() - start) / 1e6
            current = frames()
            if action == "toggle":
                actual = state()
                if not (actual < initial if i % 2 == 0 else actual == initial):
                    raise RuntimeError(f"library layout failed at toggle {i}")
            if i >= args.warmup:
                times.append(elapsed)
                advancing += current > previous
            previous = current
        ok = advancing > 0 and current > baseline if record["gpu"] else current == baseline == 0
        print(json.dumps(dict(record, action=action, samples=len(times), ok=ok,
                              gpu_frames=current - baseline, advancing_samples=advancing,
                              p50_ms=round(statistics.median(times), 3),
                              p95_ms=round(sorted(times)[math.ceil(.95 * len(times)) - 1], 3))),
              flush=True)
        if not ok:
            record.setdefault("failed_actions", []).append(action)
    if "failed_actions" in record:
        raise RuntimeError("unexpected GPU frame count")


def run(path, desktop, temp, args, record):
    app = record["app"]
    remote = app == "remote"
    proc = launch(path, desktop, temp, record["gpu"], remote)
    h = None

    def ready():
        window = find("WrtRemoteProfiles" if remote else "EventToolkitWindow", None)
        pid = D()
        if window and owner(window, c.byref(pid)) and pid.value == proc.pid:
            if visible(window) and child(window, APPS[app][0]):
                return window

    try:
        h = until(proc, ready, "window")
        check(position(h, None, 0, 0, 1440, 742, 20))
        if remote:
            send(child(h, 132), 0xF5)
        else:
            if app == "event":
                # The initial channel-list worker occupies the query slot even
                # when Quick Start is already visible and enabled.
                def channels_ready():
                    text = c.create_unicode_buffer(512)
                    result = c.c_size_t()
                    if not message(child(h, 32), 13, len(text), c.addressof(text),
                                   2, 3000, c.byref(result)):
                        return False
                    return visible(child(h, 47)) and "channels available" in text.value
                until(proc, channels_ready, "channel enumeration")
                # BM_CLICK depends on activation, which a private desktop lacks.
                send(h, 0x111, 47)  # WM_COMMAND, Application errors
            until(proc, lambda: send(child(h, 30), 4100), "fixture rows")
        time.sleep(.5)
        measure(h, app, args, record)
    finally:
        try:
            if h:
                post(h, 16, 0, 0)
            if wait(proc.process, 4000) != 0:
                check(terminate(proc.process, 1))
                wait(proc.process, 3000)
                raise RuntimeError("app required forced shutdown")
            code = D()
            check(api(kernel, "GetExitCodeProcess", w.BOOL, H, c.POINTER(D))(proc.process, c.byref(code)))
            if code.value:
                raise RuntimeError(f"unexpected exit {code.value:#x}")
        finally:
            close(proc.process)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--synthetic-dir", type=Path, required=True)
    parser.add_argument("--remote", type=Path, help="remote-workspace.exe override")
    parser.add_argument("--app", choices=APPS, help="Run just one application")
    parser.add_argument("--samples", type=int, default=60)
    parser.add_argument("--warmup", type=int, default=6)
    args = parser.parse_args()
    if args.samples < 2 or args.warmup < 0 or args.samples % 2 or args.warmup % 2:
        parser.error("use even counts, samples >= 2 and warmup >= 0")
    name = "Preview4-" + uuid.uuid4().hex
    original = api(user, "GetThreadDesktop", H, D)(kernel.GetCurrentThreadId())
    desktop = check(api(user, "CreateDesktopW", H, S, H, H, D, D, H)(
        name, None, None, 0, 0x1ff, None))
    switch_thread = api(user, "SetThreadDesktop", w.BOOL, H)
    failures = 0
    try:
        check(switch_thread(desktop))  # Never switch the visible desktop.
        user.SetProcessDPIAware()
        for index, (app, (_, marker)) in enumerate(APPS.items()):
            if args.app and args.app != app:
                continue
            path = args.synthetic_dir / (app + "-viewer.exe")
            if app == "remote":
                path = args.remote or args.synthetic_dir / "remote-workspace.exe"
            record = dict(app=app, warmup=args.warmup)
            try:
                binary = path.read_bytes()
                if marker and (marker not in binary or b"Atlas" not in binary):
                    raise ValueError("Atlas fixture marker missing, refusing launch")
                record["sha256"] = hashlib.sha256(binary).hexdigest()
            except (OSError, ValueError) as error:
                print(json.dumps(dict(record, ok=False, error=str(error))), flush=True)
                failures += 1
                continue
            for gpu in (bool(index % 2), not index % 2):
                trial = dict(record, gpu=gpu)
                try:
                    with tempfile.TemporaryDirectory() as temp:
                        run(path.resolve(), name, temp, args, trial)
                except Exception as error:
                    print(json.dumps(dict(trial, ok=False, error=str(error))), flush=True)
                    failures += 1
    finally:
        check(switch_thread(original))
        check(api(user, "CloseDesktop", w.BOOL, H)(desktop))
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
