param($Exe)
$ErrorActionPreference="Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class CordRes {
 [DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern IntPtr BeginUpdateResource(string path,bool clear);
 [DllImport("kernel32",CharSet=CharSet.Unicode)] static extern bool UpdateResource(IntPtr h,IntPtr type,IntPtr id,ushort lang,byte[] buf,uint len);
 [DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern bool EndUpdateResource(IntPtr h,bool discard);
 public static void Put(IntPtr h,int type,int id,byte[] bytes){ if(!UpdateResource(h,(IntPtr)type,(IntPtr)id,0,bytes,(uint)bytes.Length))throw new Exception();}
}
"@
$src=[Drawing.Image]::FromFile("$PSScriptRoot/BloodCord.png")
$h=[CordRes]::BeginUpdateResource((Resolve-Path $Exe).Path,$false)
if(!$h){throw 'Cannot open executable resources'}
$cancel=$true
try {
 $sizes=16,20,24,32,40,48,64,96,128,256
 $group=[IO.BinaryWriter]::new([IO.MemoryStream]::new())
 $ico=[IO.BinaryWriter]::new([IO.MemoryStream]::new())
 $data=[IO.MemoryStream]::new()
 foreach($b in $group,$ico){$b.Write([uint16]0);$b.Write([uint16]1);$b.Write([uint16]$sizes.Count)}
 $id=0
 foreach($n in $sizes){
   $id++
   $bmp=[Drawing.Bitmap]::new($n,$n)
   $g=[Drawing.Graphics]::FromImage($bmp)
   $g.InterpolationMode='HighQualityBicubic'
   $g.PixelOffsetMode='HighQuality'
   $g.DrawImage($src,0,0,$n,$n)
   $g.Dispose()
   $stream=[IO.MemoryStream]::new()
   $bmp.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
   $bmp.Dispose()
   $png=$stream.ToArray()
   [CordRes]::Put($h,3,$id,$png)
   foreach($b in $group,$ico){
     $b.Write([byte]($n%256));$b.Write([byte]($n%256));$b.Write([uint16]0);$b.Write([uint16]1);$b.Write([uint16]32);$b.Write([uint32]$png.Length)
   }
   $group.Write([uint16]$id)
   $ico.Write([uint32](6+16*$sizes.Count+$data.Length))
   $data.Write($png,0,$png.Length)
 }
 $ico.Write($data.ToArray())
 [IO.File]::WriteAllBytes("$PSScriptRoot/BloodCord.ico",$ico.BaseStream.ToArray())
 [CordRes]::Put($h,14,1,$group.BaseStream.ToArray())
 foreach($kind in 0..5){
   $bmp=[Drawing.Bitmap]::new(64,64)
   $g=[Drawing.Graphics]::FromImage($bmp)
   $g.SmoothingMode='AntiAlias'
   $g.InterpolationMode='HighQualityBicubic'
   $p=[Drawing.Pen]::new([Drawing.Color]::FromArgb(245,242,248),5)
   $p.StartCap='Round';$p.EndCap='Round'
   if(!$kind){$g.DrawImage($src,0,0,64,64)}
   elseif($kind -le 2){
     $g.DrawArc($p,23,5,18,18,180,180);$g.DrawLine($p,23,14,23,29);$g.DrawLine($p,41,14,41,29);$g.DrawArc($p,23,20,18,18,0,180)
     $g.DrawArc($p,14,11,36,36,0,180);$g.DrawLine($p,32,47,32,56);$g.DrawLine($p,24,56,40,56)
   }elseif($kind -le 4){
     $g.DrawArc($p,9,9,46,46,180,180)
     $g.DrawRectangle($p,9,32,10,19);$g.DrawRectangle($p,45,32,10,19)
   }else{
     $g.TranslateTransform(32,32)
     $g.DrawEllipse($p,-19,-19,38,38);$g.DrawEllipse($p,-7,-7,14,14)
     $p.Width=8
     foreach($i in 1..8){$g.DrawLine($p,0,19,0,24);$g.RotateTransform(45)}
   }
   if($kind -in 2,4){$p.Width=11;$p.Color=[Drawing.Color]::FromArgb(35,24,30);$g.DrawLine($p,9,8,55,55);$p.Width=6;$p.Color=[Drawing.Color]::FromArgb(255,73,91);$g.DrawLine($p,9,8,55,55)}
   $g.Dispose();$p.Dispose()
   $pixels=[byte[]]::new(16384)
   for($y=0;$y -lt 64;$y++){for($x=0;$x -lt 64;$x++){
     $c=$bmp.GetPixel($x,$y);$off=4*($y*64+$x)
     $pixels[$off]=$c.R;$pixels[$off+1]=$c.G;$pixels[$off+2]=$c.B;$pixels[$off+3]=$c.A
   }}
   [CordRes]::Put($h,10,(200+$kind),$pixels)
   $bmp.Dispose()
 }
 $cancel=$false
}finally{
 $src.Dispose()
 if(![CordRes]::EndUpdateResource($h,$cancel)){throw 'Failed to write resources'}
}
