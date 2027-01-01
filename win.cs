using System; using System.IO; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices; using System.Reflection; using System.Diagnostics;
#if ALPHA
[assembly: AssemblyTitle("Alpha")]
#else
[assembly: AssemblyTitle("Beta")]
#endif
class W : Form { string n; int c; Stopwatch s=Stopwatch.StartNew();
 public W(string t){ n=t; Text=t; BackColor= t.StartsWith("Alpha")?Color.SteelBlue:Color.DarkOliveGreen; StartPosition=FormStartPosition.Manual; Size=new Size(500,350); Location=new Point(60+t.Length*10,60+t[t.Length-1]%7*30);
  Paint+=(a,b)=>{ b.Graphics.DrawRectangle(new Pen(Color.Yellow,3),1,1,ClientSize.Width-4,ClientSize.Height-4); b.Graphics.DrawString("BOTTOM "+n,Font,Brushes.White,20,ClientSize.Height-24); }; ResizeRedraw=true; if(t.StartsWith("FULL")){ FormBorderStyle=FormBorderStyle.None; Bounds=Screen.PrimaryScreen.Bounds; BackColor=Color.Purple; } }
 protected override void WndProc(ref Message m){ if(m.Msg==5){ c++; try{ File.AppendAllText("sizes-"+n+".txt", s.ElapsedMilliseconds+" "+(m.LParam.ToInt64()&0xffff)+"x"+((m.LParam.ToInt64()>>16)&0xffff)+"\r\n"); }catch{} } base.WndProc(ref m); } }
static class P { [STAThread] static void Main(string[] a){ Application.Run(new W(a[0])); } }
