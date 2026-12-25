# Saves the big icon of a process's Whoomed window, which is what its taskbar button shows, and prints a short code for it.
param([int]$Of, [string]$Out)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Win {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr p);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern IntPtr SendMessage(IntPtr h, int m, IntPtr w, IntPtr l);
  public static IntPtr Find(uint of) { IntPtr r = IntPtr.Zero; EnumWindows((h, p) => { uint q; GetWindowThreadProcessId(h, out q); var s = new StringBuilder(64); GetWindowText(h, s, 64);
    if (q == of && IsWindowVisible(h) && s.ToString() == "Whoomed") { r = h; return false; } return true; }, IntPtr.Zero); return r; }
}
'@
$h = [Win]::Find($Of)
$icon = [Win]::SendMessage($h, 0x7F, [IntPtr]1, [IntPtr]::Zero)
if ($icon -eq [IntPtr]::Zero) { 'none'; exit }
$b = [System.Drawing.Icon]::FromHandle($icon).ToBitmap()
$m = New-Object IO.MemoryStream; $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Png)
if ($Out) { [IO.File]::WriteAllBytes($Out, $m.ToArray()) }
"$($b.Width)px " + [BitConverter]::ToString([Security.Cryptography.MD5]::Create().ComputeHash($m.ToArray())).Replace('-', '').Substring(0, 8)
