"""Compare Win32 message delivery for a single pending frame on an idle UI.
No desktop, network or profiles are accessed. Run on Windows with Python 3.11+.
"""
import ctypes as ct
from ctypes import wintypes as w
import queue
import statistics
import threading
import time

user = ct.WinDLL("user32", use_last_error=True)
kernel = ct.WinDLL("kernel32", use_last_error=True)
user.SetTimer.argtypes = (w.HWND, ct.c_size_t, w.UINT, ct.c_void_p)
user.SetTimer.restype = ct.c_size_t
user.KillTimer.argtypes = (w.HWND, ct.c_size_t)
user.PeekMessageW.argtypes = (ct.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT)
user.GetMessageW.argtypes = (ct.POINTER(w.MSG), w.HWND, w.UINT, w.UINT)
user.PostThreadMessageW.argtypes = (w.DWORD, w.UINT, w.WPARAM, w.LPARAM)
READY = 0x8000 + 27
TIMER = 0x113


def run(notify, frames=240):
    # Use a dedicated thread queue to avoid windows or input on the desktop.
    message = w.MSG()
    user.PeekMessageW(ct.byref(message), None, 0, 0, 0)
    thread_id = kernel.GetCurrentThreadId()
    timer = user.SetTimer(None, 0, 16, None)
    if not timer:
        raise ct.WinError(ct.get_last_error())
    pending = queue.Queue(maxsize=1)
    errors = []
    delays = []

    def worker():
        start = time.perf_counter()
        for index in range(frames):
            time.sleep(max(0, start + index / 60 - time.perf_counter()))
            try:
                pending.put_nowait(time.perf_counter_ns())
            except queue.Full:
                continue
            if notify and not user.PostThreadMessageW(thread_id, READY, 0, 0):
                errors.append(ct.get_last_error())
                return

    thread = threading.Thread(target=worker)
    thread.start()
    try:
        deadline = time.monotonic() + 12
        while thread.is_alive() or not pending.empty():
            if time.monotonic() > deadline:
                raise TimeoutError("Frame delivery timed out")
            if user.GetMessageW(ct.byref(message), None, 0, 0) <= 0:
                raise RuntimeError("Message loop stopped")
            if message.message not in (TIMER, READY):
                continue
            try:
                sent = pending.get_nowait()
            except queue.Empty:
                continue
            delays.append((time.perf_counter_ns() - sent) / 1e6)
    finally:
        thread.join(timeout=5)
        user.KillTimer(None, timer)
    if errors or thread.is_alive() or len(delays) < 2:
        raise RuntimeError("Incomplete measurement", errors)
    print("posted" if notify else "timer", len(delays), "of", frames,
          "p50_ms", round(statistics.median(delays), 3),
          "p95_ms", round(statistics.quantiles(delays, n=20)[18], 3))


if __name__ == "__main__":
    for enabled in (False, True, True, False):
        run(enabled)
