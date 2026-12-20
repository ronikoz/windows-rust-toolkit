"""Run Win32 workflow checks on a private desktop. Never activate it."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import sys, subprocess, time, uuid, traceback
if not __debug__:
    raise SystemExit("Run with Python assertions enabled")
u=c.WinDLL('user32',use_last_error=True)
k=c.WinDLL('kernel32',use_last_error=True)
H=w.HANDLE
I=c.c_ssize_t
def bind(lib,name,result,*args):
 f=getattr(lib,name);f.restype=result;f.argtypes=args;return f
def ui(name,result,*args):return bind(u,name,result,*args)
class Start(c.Structure):
 _fields_=[('cb',w.DWORD),('reserved',H),('desktop',w.LPWSTR),('title',H),('flags',w.DWORD*9),('data',H*4)]
class Proc(c.Structure):
 _fields_=[('process',H),('thread',H),('pid',w.DWORD),('tid',w.DWORD)]
def launch(name,args):
 info=Start();info.cb=c.sizeof(Start);info.desktop=name
 assert info.cb==104
 p=Proc()
 command=c.create_unicode_buffer(subprocess.list2cmdline(list(map(str,args))))
 if not bind(k,'CreateProcessW',w.BOOL,w.LPCWSTR,w.LPWSTR,H,H,w.BOOL,w.DWORD,H,H,c.POINTER(Start),c.POINTER(Proc))(str(args[0]),command,None,None,False,0x08000000,None,None,c.byref(info),c.byref(p)):raise c.WinError(c.get_last_error())
 k.CloseHandle(H(p.thread))
 return p
def run():
 name='Toolkit-'+uuid.uuid4().hex
 handle=ui('CreateDesktopW',H,w.LPCWSTR,H,H,w.DWORD,w.DWORD,H)(name,None,None,0,0x1ff,None)
 if not handle:raise c.WinError(c.get_last_error())
 try:
  report=Path(sys.argv[2]).resolve()
  p=launch(name,[sys.executable,Path(__file__).resolve(),*sys.argv[1:],'--desktop',name])
  try:
   if k.WaitForSingleObject(H(p.process),150000)!=0:raise TimeoutError('UI checks timed out')
   code=w.DWORD()
   assert k.GetExitCodeProcess(H(p.process),c.byref(code))
   if report.exists():print(report.read_text())
   if code.value:raise RuntimeError('Desktop checks failed')
  finally:k.CloseHandle(H(p.process))
 finally:u.CloseDesktop(H(handle))
send=ui('SendMessageW',I,H,w.UINT,I,I)
post=ui('PostMessageW',w.BOOL,H,w.UINT,I,I)
child=ui('GetDlgItem',H,H,c.c_int)
visible=ui('IsWindowVisible',w.BOOL,H)
find=ui('FindWindowW',H,w.LPCWSTR,w.LPCWSTR)
def read(h):
 b=c.create_unicode_buffer(8192);send(h,13,len(b),c.addressof(b));return b.value
def write(h,s):
 b=c.create_unicode_buffer(s);send(h,12,0,c.addressof(b))
def wait(fn,desc):
 until=time.monotonic()+15
 while time.monotonic()<until:
  v=fn()
  if v:return v
  time.sleep(.08)
 raise TimeoutError(desc)
def rect(h):
 r=w.RECT();assert u.GetWindowRect(H(h),c.byref(r));return r
def click(h,i):send(child(h,i),245,0,0)
def palette(h,q):
 click(h,204)
 assert visible(child(child(h,219),221))
 write(child(child(h,219),221),q)
 assert send(child(child(h,219),222),0x18b,0,0)==1,q
 post(child(child(h,219),221),256,13,0)
 wait(lambda:not visible(child(child(h,219),221)),q)
def check_layout(h,app):
 context=ui('GetWindowDpiAwarenessContext',H,H)(h)
 assert ui('AreDpiAwarenessContextsEqual',w.BOOL,H,H)(context,H(-5)),(app,'GDI scaling')
 move=ui('SetWindowPos',w.BOOL,H,H,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT)
 original=rect(h)
 for width,height in [(960,680),(1280,800),(original.right-original.left,original.bottom-original.top)]:
  assert move(h,None,0,0,width,height,0x16)
  frame=rect(h)
  rail=[child(h,i) for i in range(200,206)]
  assert all(visible(button) and read(button).strip() for button in rail),(app,'unnamed navigation')
  boxes=list(map(rect,rail))
  assert all(a.bottom<=b.top for a,b in zip(boxes,boxes[1:])),(app,'overlap')
  assert all(frame.left<=r.left<r.right<=frame.right and frame.top<=r.top<r.bottom<=frame.bottom for r in boxes),(app,'clipping')
  click(h,204)
  panel=child(h,219)
  box=rect(panel)
  assert frame.left<=box.left<box.right<=frame.right and frame.top<=box.top<box.bottom<=frame.bottom,(app,'palette bounds')
  post(child(panel,221),256,27,0)
  wait(lambda:not visible(panel),'dismiss after resize')

def check(out,folder,desk):
 actual=c.create_unicode_buffer(256);n=w.DWORD()
 hd=ui('GetThreadDesktop',H,w.DWORD)(k.GetCurrentThreadId())
 assert u.GetUserObjectInformationW(H(hd),2,actual,c.sizeof(actual),c.byref(n))
 assert actual.value==desk
 print('Isolated desktop confirmed',file=out,flush=True)
 for app in ['network','service','firewall','event','resource']:
  p=launch(desk,[folder/(app+'-viewer.exe')])
  try:
   h=wait(lambda:find('EventToolkitWindow',None),app)
   wait(lambda:visible(h),'visible')
   if app=='event':
    # The window can appear before channel enumeration finishes.
    wait(lambda:'Run query' in read(child(h,32)), 'event channel readiness')
    click(h,49)  # Inspect all recent levels, including healthy systems without errors.
   table=child(h,30)
   wait(lambda:send(table,4100,0,0)>0,app+' rows')
   time.sleep(.3)
   check_layout(h,app)
   bar=child(h,211)
   start=rect(bar).top
   click(h,204)
   panel=child(h,219)
   query=child(panel,221)
   choices=child(panel,222)
   write(query,'unknown-command-xyz')
   assert send(choices,0x18b,0,0)==0
   post(query,256,13,0)
   time.sleep(.1)
   assert visible(query),'empty Enter closed palette'
   for phrase in ['reload','shortcuts','find','expand details']:
    write(query,phrase)
    assert send(choices,0x18b,0,0)==1,(app,phrase)
   post(query,256,27,0)
   wait(lambda:not visible(query),'dismiss')
   palette(h,'expand details')
   wait(lambda:rect(bar).top<start,app+' inspector')
   palette(h,'reset inspector')
   wait(lambda:rect(bar).top==start,'reset')
   send(bar,513,1,4<<16)
   send(bar,512,1,(-25&65535)<<16)
   send(bar,514,0,0)
   assert rect(bar).top<start,'drag'
   palette(h,'reset inspector')
   click(h,204)
   post(child(child(h,219),221),256,27,0)
   wait(lambda:not visible(child(child(h,219),221)),'Escape')
   print(app,'palette, resize, drag and Escape passed',file=out,flush=True)
  finally:
   if 'h' in locals() and h:post(h,16,0,0)
   if k.WaitForSingleObject(H(p.process),4000)!=0:k.TerminateProcess(H(p.process),1)
   k.CloseHandle(H(p.process))
if __name__=='__main__':
 if '--desktop' not in sys.argv:run()
 else:
  with open(sys.argv[2],'x',encoding='utf8') as out:
   try:check(out,Path(sys.argv[1]).resolve(),sys.argv[-1])
   except BaseException:
    traceback.print_exc(file=out)
    sys.exit(1)
