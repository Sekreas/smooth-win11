Add-Type -AssemblyName System.Windows.Forms,System.Drawing,UIAutomationClient,UIAutomationTypes
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class U { public struct R { public int l,t,r,b; }
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string n);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int c);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out R r);
[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
[DllImport("user32.dll")] public static extern bool IsWindowArranged(IntPtr h);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int a,out R r,int n);
[DllImport("user32.dll")] public static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);
[DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,int d,UIntPtr e);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
[DllImport("user32.dll")] static extern bool SystemParametersInfo(int a,int b,ref R r,int c);
public static IntPtr Find(string n){ return FindWindow(null,n); }
public static string Front(){ var b=new StringBuilder(200); GetWindowText(GetForegroundWindow(),b,200); return b.ToString(); }
public static string Work(){ R r=new R(); SystemParametersInfo(48,0,ref r,0); return r.l+","+r.t+","+r.r+","+r.b; }
public static string Seen(IntPtr h){ R r; DwmGetWindowAttribute(h,9,out r,16); return r.l+","+r.t+","+r.r+","+r.b+(IsZoomed(h)?" zoomed":"")+(IsWindowArranged(h)?" arranged":""); } }
"@
[U]::SetProcessDPIAware() | Out-Null
function Keys([int[]]$k){ foreach($x in $k){ $e=if($x -in 0x5B,0x25,0x26,0x27,0x28){1}else{0}; [U]::keybd_event($x,0,$e,[UIntPtr]::Zero); Start-Sleep -m 40 }; [array]::Reverse($k); foreach($x in $k){ $e=if($x -in 0x5B,0x25,0x26,0x27,0x28){3}else{2}; [U]::keybd_event($x,0,$e,[UIntPtr]::Zero); Start-Sleep -m 40 } }
function Mouse-To($x,$y){ [U]::SetCursorPos($x,$y)|Out-Null; [U]::mouse_event(1,1,0,0,[UIntPtr]::Zero); Start-Sleep -m 60; [U]::mouse_event(1,-1,0,0,[UIntPtr]::Zero) }
function Click($x,$y){ Mouse-To $x $y; Start-Sleep -m 150; [U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); Start-Sleep -m 60; [U]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }
function Shot($n){ $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; $g=[Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0,0,0,0,$i.Size); $m=New-Object IO.MemoryStream; $i.Save($m,[Drawing.Imaging.ImageFormat]::Jpeg); Write-Host ("SHOT $n " + [Convert]::ToBase64String($m.ToArray())) }
function Win($t){ [U]::Find($t) }
function State($l){ Write-Host "[$l] work $([U]::Work()) front '$([U]::Front())'"; foreach($t in $tits){ $h=Win $t; if($h -ne [IntPtr]::Zero){ $s=if(Test-Path "sizes-$t.txt"){(Get-Content "sizes-$t.txt").Count}else{0}; Write-Host "   $t $([U]::Seen($h)) sizes=$s" } } }
function Smooth-Elements(){ $p=(Get-Process smooth -EA SilentlyContinue).Id; $r=[Windows.Automation.AutomationElement]::RootElement; $out=@(); foreach($id in $p){ $c=New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ProcessIdProperty),$id; foreach($w in $r.FindAll([Windows.Automation.TreeScope]::Children,$c)){ foreach($e in $w.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)){ $out+=[pscustomobject]@{n=$e.Current.Name;r=$e.Current.BoundingRectangle} } } }; $out }
function Spot($name){ $e=Smooth-Elements | ?{ $_.n -like $name -and -not $_.r.IsEmpty } | select -First 1; if($e){ ,@([int]($e.r.X+$e.r.Width/2),[int]($e.r.Y+$e.r.Height/2)) } else { Write-Host "NO SPOT $name"; $null } }
