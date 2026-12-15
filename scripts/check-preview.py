"""Check the synthetic preview only, via Windows UI Automation."""
import ctypes
import sys
import time
from ctypes import wintypes
import comtypes.client as client

if not __debug__:
    raise RuntimeError("Run without Python optimization so validation is enabled")

u = client.GetModule("UIAutomationCore.dll")
api = client.CreateObject(u.CUIAutomation, interface=u.IUIAutomation)
hwnd = int(sys.argv[1])
root = api.ElementFromHandle(hwnd)
post = ctypes.windll.user32.PostMessageW
post.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]


def elements(kind):
    condition = api.CreatePropertyCondition(u.UIA_ControlTypePropertyId, kind)
    result = root.FindAll(4, condition)
    return [result.GetElement(i) for i in range(result.Length)]


def key(code):
    for msg in (0x100, 0x101):
        if not post(hwnd, msg, code, 1):
            raise ctypes.WinError()
    time.sleep(.35)


def selected():
    return [r.CurrentName for r in elements(u.UIA_DataItemControlTypeId)
            if r.CurrentName.endswith(" selected")]


elements(u.UIA_ButtonControlTypeId)
time.sleep(.6)
root = root.FindFirst(4, api.CreatePropertyCondition(u.UIA_NamePropertyId, "Event Viewer"))
assert root, "Missing application node"
buttons = elements(u.UIA_ButtonControlTypeId)
headers = [e.CurrentName for e in elements(u.UIA_DataItemControlTypeId)
           if e.CurrentAriaRole == "columnheader"]
grids = elements(u.UIA_DataGridControlTypeId)
print("Focusable buttons", sum(bool(b.CurrentIsKeyboardFocusable) for b in buttons),
      "headers", headers, "grids", len(grids), "selected rows", len(selected()))
assert len(buttons) == 5 and all(b.CurrentIsKeyboardFocusable for b in buttons)
assert len(grids) == 1 and grids[0].CurrentIsKeyboardFocusable
assert headers in (["TIME UTC","LEVEL","EVENT ID","PROVIDER","RECORD"],
                   ["TIME UTC","LEVEL","EVENT ID","PROVIDER","MESSAGE","RECORD"])
before = selected()
assert len(before) == 1
key(0x28)
after = selected()
assert len(after) == 1 and before != after, "Down did not move selection"
assert any(r.CurrentHasKeyboardFocus and r.CurrentName == after[0]
           for r in elements(u.UIA_DataItemControlTypeId)), "Selection lacks UIA focus"
key(9)
assert any(b.CurrentHasKeyboardFocus for b in buttons), "Tab did not reach a button"
assert buttons[0].CurrentHasKeyboardFocus and "Demo" in buttons[0].CurrentName
key(13)
assert selected() == before, "Enter did not reload the demo"
print("PASS selection movement, active row focus, Tab and Enter")
