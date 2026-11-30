# Sistem bellek özeti (GetPerformanceInfo) + süreç toplamı: sızıntı ölçümü için tek satır.
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class PI {
  [StructLayout(LayoutKind.Sequential)] public struct P {
    public uint cb; public UIntPtr CommitTotal, CommitLimit, CommitPeak, PhysicalTotal, PhysicalAvailable,
    SystemCache, KernelTotal, KernelPaged, KernelNonpaged, PageSize; public uint HandleCount, ProcessCount, ThreadCount; }
  [DllImport("psapi.dll")] public static extern bool GetPerformanceInfo(out P p, uint cb);
}
'@
$p = New-Object PI+P
[void][PI]::GetPerformanceInfo([ref]$p, [Runtime.InteropServices.Marshal]::SizeOf($p))
$pg = [double]$p.PageSize.ToUInt64()
function mb($v) { [math]::Round($v.ToUInt64() * $pg / 1MB) }
$priv = [math]::Round((Get-Process | Measure-Object PagedMemorySize64 -Sum).Sum / 1MB)
$rt = @(Get-Process -Name yeni-runtime -ErrorAction SilentlyContinue).Count
"commit={0} kpaged={1} knonpaged={2} handles={3} procs={4} procpriv={5} sahipsiz={6} runtime_kalan={7}" -f (mb $p.CommitTotal), (mb $p.KernelPaged), (mb $p.KernelNonpaged), $p.HandleCount, $p.ProcessCount, $priv, ((mb $p.CommitTotal) - $priv), $rt
