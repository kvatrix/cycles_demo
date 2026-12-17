"""One test-owned process, on a physical non-primary monitor. No foreground activation."""
import ctypes as C, json, os, pathlib, subprocess, socket, sys, time
from ctypes import wintypes as W
u=C.windll.user32
u.SetProcessDPIAware()
def adapter_path(dist):
    return pathlib.Path(os.environ.get('CYCLES_TEST_HLAE_DLL',str(pathlib.Path.home()/'Desktop/HLAE_A/x64/AfxHookSource2.dll')))
class Monitor(C.Structure):
    _fields_=[('size',W.DWORD),('rect',W.RECT),('work',W.RECT),('flags',W.DWORD),('device',W.WCHAR*32)]
def destination():
    found=[]
    cb=C.WINFUNCTYPE(W.BOOL,W.HANDLE,W.HDC,C.POINTER(W.RECT),W.LPARAM)
    @cb
    def add(h,dc,r,arg):
        m=Monitor();m.size=C.sizeof(m)
        if u.GetMonitorInfoW(W.HANDLE(h),C.byref(m)) and not m.flags&1:
            found.append((m.device,m.work.left,m.work.top,m.work.right,m.work.bottom))
        return 1
    u.EnumDisplayMonitors(None,None,add,0)
    if not found:raise RuntimeError('Second display unavailable; CS2 was not launched')
    return sorted(found,key=lambda m:(not m[0].endswith('DISPLAY2'),m[0]))[0]
def process(dist,port):
    ps="""$rows=@(Get-CimInstance Win32_Process -Filter "name='cs2.exe'"|ForEach-Object {
    $p=Get-Process -Id $_.ProcessId
    [PSCustomObject]@{pid=$_.ProcessId;cmd=$_.CommandLine;hwnd=$p.MainWindowHandle.ToInt64();adapter=@($p.Modules|Where-Object ModuleName -eq 'AfxHookSource2.dll'|ForEach-Object FileName)}
    });ConvertTo-Json -InputObject $rows -Depth 4 -Compress"""
    rows=json.loads(subprocess.check_output(['powershell','-NoProfile','-Command',ps],creationflags=subprocess.CREATE_NO_WINDOW))
    if not rows:return None
    adapter=os.path.normcase(str(adapter_path(dist)))
    if len(rows)!=1 or f'-vconport {port} ' not in rows[0]['cmd'] or '-cyclesdemotest' not in rows[0]['cmd'] or not any(os.path.normcase(p)==adapter for p in rows[0]['adapter']):
        raise RuntimeError('Existing CS2 is not this test session; leaving it alone')
    return rows[0]
def open_test(dist,hlae,cs2,port):
    mon=destination();name,l,t,r,b=mon
    w,h=min(1280,r-l),min(720,b-t);x,y=l+(r-l-w)//2,t+(b-t-h)//2
    row=process(dist,port);p=None
    if not row:
        if '--start' not in sys.argv:raise RuntimeError('Test CS2 is not running. --start is required for a new session.')
        with socket.socket() as probe:probe.bind(('127.0.0.1',port))
        args=f'-steam -insecure -cyclesdemotest -nosound -windowed -noborder -novid -w {w} -h {h} -x {x} -y {y} -ip 127.0.0.1 -vconport {port} +sv_lan 1 +r_always_render_all_windows 1'
        assets=pathlib.Path(cs2).parents[2]/'csgo'/'assets'
        if not (assets/'editor'/'world_blades.vpk').is_file():raise RuntimeError(f'Editor assets not installed: {assets}')
        env={**os.environ,'USRLOCALCSGO':str(assets),'SDL_VIDEO_WINDOW_POS':f'{x},{y}',
             'SDL_WINDOW_ACTIVATE_WHEN_SHOWN':'0','SDL_WINDOW_ACTIVATE_WHEN_RAISED':'0',
             'SDL_VIDEO_WINDOW_ACTIVATION_WHEN_SHOWN':'0','SDL_AUDIODRIVER':'dummy','SDL_AUDIO_DRIVER':'dummy'}
        argv=[hlae,'-noConfig','-customLoader','-autoStart','-noGui','-programPath',cs2,'-cmdLine',args,'-hookDllPath',adapter_path(dist)]
        if os.environ.get('CYCLES_TEST_DIRECT')=='1':argv+=['-hookDllPath',dist/'cycles_demo.dll']
        # Explorer owns the launch lifetime, independent of the test runner's
        # Windows job. The launcher receives the SDL hints before CS2 starts.
        def quote(s):return "'"+str(s).replace("'","''")+"'"
        script=';'.join('$env:'+k+'='+quote(v) for k,v in env.items() if k.startswith('SDL_') or k=='USRLOCALCSGO')+';Set-Location '+quote(hlae.parent)+';Start-Process -FilePath '+quote(hlae)+' -ArgumentList '+quote(subprocess.list2cmdline(argv[1:]))
        import base64
        enc=base64.b64encode(script.encode('utf-16le')).decode()
        shell="(New-Object -ComObject Shell.Application).ShellExecute('powershell.exe','-NoProfile -NonInteractive -EncodedCommand "+enc+"','','open',0)"
        subprocess.run(['powershell','-NoProfile','-Command',shell],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
    return p,(x,y,w,h),name
def place(hwnd,rect):
    x,y,w,h=rect
    if not u.SetWindowPos(W.HWND(hwnd),None,x,y,w,h,0x0010|0x0004|0x0200):raise C.WinError()
    q=W.RECT()
    if not u.GetWindowRect(W.HWND(hwnd),C.byref(q)) or not (q.left==x and q.top==y and q.right==x+w and q.bottom==y+h):raise RuntimeError('Window is not on the requested display')
