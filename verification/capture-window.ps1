param([long]$Window,[string]$Png)
$ErrorActionPreference='Stop';Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CinemaFrameCapture {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr hdc,uint flags);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hwnd,ref Pt pt);
    [StructLayout(LayoutKind.Sequential)] public struct Pt {public int x,y;}
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd,out Rect r);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int x,y,right,bottom; }
}
'@
$r=New-Object CinemaFrameCapture+Rect
if(![CinemaFrameCapture]::GetClientRect([IntPtr]$Window,[ref]$r)){throw 'Invalid client'}
$pt=New-Object CinemaFrameCapture+Pt
if(![CinemaFrameCapture]::ClientToScreen([IntPtr]$Window,[ref]$pt)){throw 'Invalid window'}
$b=New-Object Drawing.Bitmap($r.right,$r.bottom);$g=[Drawing.Graphics]::FromImage($b)
try {if([CinemaFrameCapture]::GetForegroundWindow() -eq [IntPtr]$Window){$g.CopyFromScreen($pt.x,$pt.y,0,0,$b.Size)}else{$dc=$g.GetHdc();try{if(![CinemaFrameCapture]::PrintWindow([IntPtr]$Window,$dc,3)){throw 'Cannot capture test window'}}finally{$g.ReleaseHdc($dc)}}}finally{$g.Dispose()}
try {$b.Save($Png,[Drawing.Imaging.ImageFormat]::Png)}finally{$b.Dispose()}
