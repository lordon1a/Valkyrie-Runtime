# yeni-runtime sürecinin işlenmiş (commit) özel bellek bölgelerini boyut sınıfına göre toplar.
# Kullanım: bolgeler.ps1 <çıktı.tsv>   (her bölge: taban, tahsis tabanı, boyut, tür, koruma)
param([string]$Out)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class VQ {
  [StructLayout(LayoutKind.Sequential)] public struct MBI { public ulong Base, AllocBase; public uint AllocProtect, _a; public ulong Size; public uint State, Protect, Type, _b; }
  [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint a, bool i, int pid);
  [DllImport("kernel32.dll")] public static extern IntPtr VirtualQueryEx(IntPtr h, ulong addr, out MBI m, IntPtr len);
  public static List<string> Walk(int pid) {
    var r = new List<string>(); var h = OpenProcess(0x0410, false, pid); ulong a = 0; MBI m;
    while (VirtualQueryEx(h, a, out m, (IntPtr)Marshal.SizeOf(typeof(MBI))) != IntPtr.Zero) {
      if (m.State == 0x1000) r.Add(String.Format("{0:x}\t{1:x}\t{2}\t{3:x}\t{4:x}", m.Base, m.AllocBase, m.Size, m.Type, m.Protect));
      a = m.Base + m.Size; if (a == 0) break;
    }
    return r;
  }
}
'@
$p = Get-Process -Name yeni-runtime -ErrorAction Stop | Select-Object -First 1
[VQ]::Walk($p.Id) | Set-Content -Encoding ascii $Out
"private_mb={0} regions={1}" -f [math]::Round($p.PagedMemorySize64/1MB), (Get-Content $Out).Count
