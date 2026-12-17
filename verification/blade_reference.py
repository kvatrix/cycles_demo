"""Compare the whole blade silhouette, including any accidental extra meshes."""
import pathlib,struct,zlib
import numpy as np
def reference():
    # Reviewed native-compositor capture. The historical baked Fade has a
    # different palette and cannot be a colour-distance reference for CS2 paint.
    f=(pathlib.Path(__file__).parent/'held-knife-1795821395201317100.png').read_bytes()
    w,h=struct.unpack_from('>II',f,16);p=8;raw=b''
    while p<len(f):
        n,tag=struct.unpack_from('>I4s',f,p)
        if tag==b'IDAT':raw+=f[p+8:p+8+n]
        p+=12+n
    rows=np.frombuffer(zlib.decompress(raw),np.uint8).reshape(h,w*3+1)
    assert not rows[:,0].any()
    return list(np.hsplit(rows[:,1:].reshape(h,w,3)[:360],2))
def match(im,selected):
    crop=np.s_[95:194,187:271];a=im[::2,::2][crop].astype(np.int16)
    counts=[int((np.abs(a-x[crop]).max(axis=2)>25).sum()) for x in reference()]
    correct=counts[int(selected)];wrong=counts[1-int(selected)]
    assert correct<max(100,wrong*.5) and correct<250,(selected,counts)
    return counts
