import ctypes as C,struct,zlib
from ctypes import wintypes as W
import numpy as np
def shot(window):
    u,g=C.windll.user32,C.windll.gdi32
    u.SetProcessDPIAware()
    u.GetDC.argtypes=[W.HWND];u.ReleaseDC.argtypes=[W.HWND,W.HDC]
    g.CreateCompatibleDC.argtypes=[W.HDC];g.CreateCompatibleBitmap.argtypes=[W.HDC,C.c_int,C.c_int]
    g.SelectObject.argtypes=[W.HDC,W.HGDIOBJ];g.DeleteObject.argtypes=[W.HGDIOBJ];g.DeleteDC.argtypes=[W.HDC]
    u.PrintWindow.argtypes=[W.HWND,W.HDC,W.UINT]
    g.GetDIBits.argtypes=[W.HDC,W.HBITMAP,W.UINT,W.UINT,C.c_void_p,C.c_void_p,W.UINT]
    u.GetDC.restype=W.HDC;g.CreateCompatibleDC.restype=W.HDC;g.CreateCompatibleBitmap.restype=W.HBITMAP;g.SelectObject.restype=W.HGDIOBJ
    r=W.RECT();assert u.GetClientRect(window,C.byref(r))
    w,h=r.right,r.bottom; assert w>0 and h>0
    base=u.GetDC(window);dc=g.CreateCompatibleDC(base);bmp=g.CreateCompatibleBitmap(base,w,h);old=g.SelectObject(dc,bmp)
    try:
        assert u.PrintWindow(window,dc,3);g.SelectObject(dc,old)
        header=C.create_string_buffer(struct.pack('<IiiHHIIiiII',40,w,-h,1,32,0,4*w*h,0,0,0,0));out=C.create_string_buffer(w*h*4)
        assert g.GetDIBits(dc,bmp,0,h,out,header,0)==h
        return np.frombuffer(out.raw,np.uint8).reshape(h,w,4)[:,:,2::-1].copy()
    finally:
        g.DeleteObject(bmp);g.DeleteDC(dc);u.ReleaseDC(window,base)
def png(path,image):
    h,w,_=image.shape
    def chunk(t,b):return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(b''.join(b'\0'+row.tobytes() for row in image)))+chunk(b'IEND',b''))
