import os
if os.environ.get('CYCLES_TEST_DIST'):dist=pathlib.Path(os.environ['CYCLES_TEST_DIST'])
end=time.monotonic()+110

while True:
    try:s=socket.create_connection(('127.0.0.1',port),.6);break
    except OSError:
        if time.monotonic()>end:raise RuntimeError(f'CS2 did not open VConsole (HLAE exit={p.poll() if p else None})')
        time.sleep(.4)
q=queue.Queue();ver=212;ready=threading.Event()
s.settimeout(None)
def reader():
    global ver
    def read(n):
        b=bytearray()
        while len(b)<n:
            t=s.recv(n-len(b))
            if not t:raise EOFError()
            b.extend(t)
        return bytes(b)
    try:
        while True:
            tag,v,n,_=struct.unpack('>4sHIH',read(12));assert 12<=n<=8*1024*1024;b=read(n-12)
            if tag==b'AINF':ver=v;ready.set()
            if tag==b'PRNT':q.put(b[28:].split(b'\0')[0].decode('utf8','replace').strip())
    except (EOFError,OSError):pass
threading.Thread(target=reader,daemon=True).start()
editor_window=None
def cmd(t):
    global editor_window
    import os
    if os.environ.get('CYCLES_TEST_STANDALONE')=='1' and t.startswith('mirv_cycles_demo '):
        import ctypes as C
        from ctypes import wintypes as W
        from quiet import process
        if editor_window is None:editor_window=process(dist,port)
        if not editor_window:raise RuntimeError('Owned standalone session missing')
        row=editor_window
        pid=W.DWORD()
        C.windll.user32.GetWindowThreadProcessId(W.HWND(row['hwnd']),C.byref(pid))
        if pid.value!=row['pid']:raise RuntimeError('Owned standalone window changed')
        class Copy(C.Structure):
            _fields_=[('tag',C.c_size_t),('size',W.DWORD),('data',C.c_void_p)]
        text=C.create_string_buffer(t.removeprefix('mirv_cycles_demo ').encode()+b'\0')
        data=Copy(0x43444331,len(text),C.cast(text,C.c_void_p))
        send=C.windll.user32.SendMessageTimeoutW
        send.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM,W.UINT,W.UINT,C.POINTER(C.c_size_t)]
        send.restype=W.LPARAM
        result=C.c_size_t()
        if not send(row['hwnd'],0x4a,0,C.addressof(data),2,5000,C.byref(result)) or not result.value:
            raise RuntimeError('Editor did not accept the explicit test command')
        return
    b=t.encode()+b'\0';s.sendall(struct.pack('>4sHIH',b'CMND',ver,len(b)+12,0)+b)
def ask(t,span=.28):
    import os
    if os.environ.get('CYCLES_TEST_STANDALONE')=='1' and t=='mirv_cycles_demo unload':
        import subprocess
        from quiet import process
        row=process(dist,port)
        def loaded():
            text=subprocess.check_output(['powershell','-NoProfile','-Command',f"@((Get-Process -Id {row['pid']}).Modules|Where-Object ModuleName -eq 'cycles_demo.dll').Count"],creationflags=subprocess.CREATE_NO_WINDOW)
            return int(text.strip())>0
        if loaded():
            ask('mirv_cycles_demo close',max(span,.5))
            if loaded():return ['cycles_demo: draining callbacks']
        return ['cycles_demo: unloaded']
    token=uuid.uuid4().hex[:12];start='CINE_START_'+token;stop='CINE_END_'+token
    import os
    direct=os.environ.get('CYCLES_TEST_STANDALONE')=='1' and t.startswith('mirv_cycles_demo ')
    cmd('echo '+start)
    if direct:
        deadline=time.monotonic()+20
        while q.get(timeout=max(.01,deadline-time.monotonic()))!=start:
            if time.monotonic()>deadline:raise RuntimeError('Test command marker missing')
    cmd(t);time.sleep(span);cmd('echo '+stop);lines=[];end=time.monotonic()+20;began=direct
    while True:
        try:l=q.get(timeout=max(.01,end-time.monotonic()))
        except queue.Empty:raise RuntimeError('Console timeout after '+t+': '+repr(lines[-5:]))
        if l==start:began=True;continue
        if l==stop and began:return lines
        if began:lines.append(l)
