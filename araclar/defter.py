"""Bellek defteri: oyunun belleğinin her MB'ı kimin, ne kadarı gerçekten RAM'de.

Neden: 01.12 ölçümünde süreç 15-16 GB tutarken mem yalnız ~6.5 GB'ın sahibini biliyordu ve RAM
yetmediği için oyun diskle sayfalıyordu (yr-1201-0131). Neyi keseceğimizi bilmek için her parçanın
sahibi ve RAM'deki payı gerekiyor.

Nasıl: süreci dışarıdan okur, hiçbir şey değiştirmez (PROCESS_QUERY_INFORMATION | PROCESS_VM_READ).
  1. VirtualQueryEx ile adres uzayını yürür (commit edilmiş her bölge).
  2. QueryWorkingSetEx ile her bölgenin 64 KiB'da bir sayfasını yoklar: RAM'de mi (yaklaşık pay).
  3. Bölgeyi adresine göre mem'in log'daki bölgesiyle eşler ("mem: <ad> N MiB at 0x..."); DLL'leri ve
     eşlenmiş dosyaları adıyla; mem'in tanımadığı büyük parçaları adresiyle ayrı listeler.

Kullanım:
  python -I araclar/defter.py <AD> [saniyeler=30,110]
    koşu başlarken çağrılır (kosu.sh DEFTER=... ile); süreç açılınca verilen saniyelerde döküm alır,
    logs/<AD>.defter.txt dosyasına yazar.
"""
import ctypes as C
import ctypes.wintypes as W
import os
import re
import subprocess
import sys
import time

LOGS = r"C:\CLLL\.calisma\nr-run\logs"
MB = 1 << 20
SAMPLE = 64 * 1024  # residency is probed once per 64 KiB

k32 = C.WinDLL("kernel32", use_last_error=True)
psapi = C.WinDLL("psapi", use_last_error=True)
MEM_COMMIT, MEM_FREE = 0x1000, 0x10000
TYPES = {0x20000: "private", 0x40000: "mapped", 0x1000000: "image"}


class MBI(C.Structure):
    _fields_ = [("BaseAddress", C.c_uint64), ("AllocationBase", C.c_uint64), ("AllocationProtect", W.DWORD),
                ("PartitionId", W.WORD), ("RegionSize", C.c_uint64), ("State", W.DWORD), ("Protect", W.DWORD), ("Type", W.DWORD)]


class WSX(C.Structure):
    _fields_ = [("VirtualAddress", C.c_uint64), ("Attributes", C.c_uint64)]


class PMC(C.Structure):
    _fields_ = [("cb", W.DWORD), ("PageFaultCount", W.DWORD)] + [(n, C.c_size_t) for n in (
        "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
        "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")]


k32.VirtualQueryEx.argtypes = [W.HANDLE, C.c_uint64, C.POINTER(MBI), C.c_size_t]
k32.VirtualQueryEx.restype = C.c_size_t
k32.OpenProcess.restype = W.HANDLE
psapi.QueryWorkingSetEx.argtypes = [W.HANDLE, C.c_void_p, W.DWORD]
psapi.GetMappedFileNameW.argtypes = [W.HANDLE, C.c_uint64, C.c_wchar_p, W.DWORD]
psapi.GetProcessMemoryInfo.argtypes = [W.HANDLE, C.c_void_p, W.DWORD]

REGION = re.compile(r"^mem: (.+?) (\d+) (MiB|KiB) at (0x[0-9a-f]+)")


def pid_of(name="yeni-runtime"):
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}.exe", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        p = [x.strip('"') for x in line.split('","')]
        if len(p) > 1 and p[0].lower().startswith(name):
            return int(p[1])
    return None


def mem_regions(ad):
    """(start, end, name) of every region mem logged, smallest first so the tightest match wins."""
    out = []
    try:
        with open(os.path.join(LOGS, ad + ".log"), encoding="utf-8", errors="replace") as f:
            for line in f:
                if line.startswith("mem: "):
                    m = REGION.match(line)
                    if m:
                        size = int(m[2]) * (MB if m[3] == "MiB" else 1024)
                        start = int(m[4], 16)
                        out.append((start, start + max(size, 1), "mem: " + re.sub(r" \(.*", "", m[1])))
    except OSError:
        pass
    out.sort(key=lambda r: r[1] - r[0])
    return out


def owner_of(addr, regions):
    for s, e, n in regions:
        if s <= addr < e:
            return n
    return None


def resident(h, start, size):
    """Bytes of [start, start+size) in the working set, estimated from one probe each 64 KiB."""
    n = max(size // SAMPLE, 1)
    step = size // n
    arr = (WSX * n)()
    for i in range(n):
        arr[i].VirtualAddress = start + i * step
    if not psapi.QueryWorkingSetEx(h, arr, C.sizeof(arr)):
        return 0
    valid = sum(1 for i in range(n) if arr[i].Attributes & 1)
    return valid * size // n


def snapshot(h, regions):
    rows = {}
    big = []
    addr, m = 0, MBI()
    name_buf = C.create_unicode_buffer(520)
    names = {}
    while addr < 0x7FFF_FFFF_0000:
        if not k32.VirtualQueryEx(h, addr, C.byref(m), C.sizeof(m)):
            break
        if m.State == MEM_COMMIT:
            t = TYPES.get(m.Type, hex(m.Type))
            who = owner_of(m.BaseAddress, regions)
            if who is None and m.Type in (0x40000, 0x1000000):
                if m.AllocationBase not in names:
                    names[m.AllocationBase] = name_buf.value.rsplit("\\", 1)[-1] if psapi.GetMappedFileNameW(h, m.BaseAddress, name_buf, 520) else ""
                nm = names[m.AllocationBase]
                if nm:
                    who = ("dll: " if m.Type == 0x1000000 else "file: ") + nm
            res = resident(h, m.BaseAddress, m.RegionSize)
            if who is None:
                who = f"outside mem: {t}"
                big.append((m.AllocationBase, t, m.RegionSize, m.Protect, res))
            r = rows.setdefault(who, [0, 0, 0])
            r[0] += m.RegionSize
            r[1] += res
            r[2] += 1
        nxt = m.BaseAddress + m.RegionSize
        if nxt <= addr:
            break
        addr = nxt
    # Unknown pieces by allocation base (what to look for next).
    by_base = {}
    for base, t, size, prot, res in big:
        b = by_base.setdefault(base, [t, 0, set(), 0])
        b[1] += size
        b[2].add(hex(prot))
        b[3] += res
    return rows, by_base


PROT = {0x4: "RW", 0x404: "RW yazma-birleşik", 0x204: "RW önbelleksiz", 0x2: "R", 0x20: "RX", 0x40: "RWX", 0x104: "RW guard"}


def split(by_base):
    """mem'in tanımadığı özel bellek: koruma x ayırma boyu sınıfı -> [commit, RAM, ayırma sayısı].
    Sürücünün yükleme yığınları çoğunlukla 64 MB yazma-birleşik; Rust/CRT yığını küçük RW parçalar."""
    out = {}
    for base, (t, size, prots, res) in by_base.items():
        if t != "private":
            continue
        cls = "<1 MB" if size < MB else "1-64 MB" if size < 64 * MB else "64-256 MB" if size < 256 * MB else ">=256 MB"
        pr = "+".join(PROT.get(int(x, 16), x) for x in sorted(prots))
        r = out.setdefault((pr, cls), [0, 0, 0])
        r[0] += size
        r[1] += res
        r[2] += 1
    return out


def write(f, t, h, rows, by_base):
    p = PMC()
    p.cb = C.sizeof(p)
    psapi.GetProcessMemoryInfo(h, C.byref(p), p.cb)
    total = sum(r[0] for r in rows.values())
    res = sum(r[1] for r in rows.values())
    f.write(f"\n== {t:.0f} s: committed {total / MB:,.0f} MB, of it in RAM ~{res / MB:,.0f} MB; "
            f"process private {p.PrivateUsage / MB:,.0f} MB, working set {p.WorkingSetSize / MB:,.0f} MB\n")
    f.write(f"{'sahip':<62}{'commit MB':>11}{'RAM MB':>9}{'RAM %':>7}{'parça':>7}\n")
    for who, (c, r, n) in sorted(rows.items(), key=lambda kv: -kv[1][0]):
        if c < 8 * MB:
            continue
        f.write(f"{who[:61]:<62}{c / MB:>11,.0f}{r / MB:>9,.0f}{100 * r / max(c, 1):>7.0f}{n:>7}\n")
    small = [(w, v) for w, v in rows.items() if v[0] < 8 * MB]
    if small:
        f.write(f"{'(8 MB altı ' + str(len(small)) + ' sahip)':<62}{sum(v[0] for _, v in small) / MB:>11,.0f}{sum(v[1] for _, v in small) / MB:>9,.0f}\n")
    f.write("\nmem'in tanımadığı özel bellek, koruma ve ayırma boyuna göre:\n")
    f.write(f"  {'koruma':<28}{'ayırma boyu':<12}{'commit MB':>10}{'RAM MB':>8}{'ayırma':>8}\n")
    for (pr, cls), (c, r, n) in sorted(split(by_base).items(), key=lambda kv: -kv[1][0]):
        if c >= 4 * MB:
            f.write(f"  {pr[:27]:<28}{cls:<12}{c / MB:>10,.0f}{r / MB:>8,.0f}{n:>8}\n")
    f.write("\nmem'in tanımadığı en büyük parçalar (ayırma tabanı):\n")
    for base, (t, size, prots, res) in sorted(by_base.items(), key=lambda kv: -kv[1][1])[:15]:
        f.write(f"  {base:#016x} {t:<8} {size / MB:>9,.0f} MB  RAM {res / MB:>6,.0f} MB  koruma {','.join(sorted(prots))}\n")
    f.flush()


def main():
    ad = sys.argv[1]
    times = [float(x) for x in (sys.argv[2] if len(sys.argv) > 2 else "30,110").split(",")]
    pid = None
    for _ in range(240):
        pid = pid_of()
        if pid:
            break
        time.sleep(0.5)
    if not pid:
        return
    h = k32.OpenProcess(0x0400 | 0x0010, False, pid)
    if not h:
        return
    t0 = time.time()
    with open(os.path.join(LOGS, ad + ".defter.txt"), "w", encoding="utf-8") as f:
        f.write(f"Bellek defteri {ad} (pid {pid}); RAM payı 64 KiB'da bir yoklamayla tahmin\n")
        for t in times:
            while time.time() - t0 < t:
                if pid_of() != pid:
                    return
                time.sleep(1)
            t1 = time.time()
            rows, by_base = snapshot(h, mem_regions(ad))
            write(f, time.time() - t0, h, rows, by_base)
            f.write(f"(döküm {time.time() - t1:.1f} s sürdü)\n")


if __name__ == "__main__":
    main()
