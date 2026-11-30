"""Dış bellek röntgeni: yeni-runtime.exe'nin adres uzayını VirtualQueryEx ile dışarıdan yürür.

Kullanım: python -I rontgen.py <çıktı_klasörü> [aralık_s=4] [en_fazla_s=120]
Süreç açılana kadar bekler; her aralıkta bir döküm alır; özel commit'in en yüksek olduğu dökümü
ve sonuncuyu yazar: <çıktı>/rontgen_tepe.tsv, rontgen_son.tsv (ayırma tabanı başına satır),
rontgen_ozet.txt (tür × durum toplamları, her dökümün zamanı).
Süreçte hiçbir şey değiştirmez (yalnız PROCESS_QUERY_INFORMATION | PROCESS_VM_READ).
"""
import ctypes as C
import ctypes.wintypes as W
import os
import sys
import time

k32 = C.WinDLL("kernel32", use_last_error=True)
psapi = C.WinDLL("psapi", use_last_error=True)


class MBI(C.Structure):
    _fields_ = [("BaseAddress", C.c_uint64), ("AllocationBase", C.c_uint64), ("AllocationProtect", W.DWORD),
                ("PartitionId", W.WORD), ("RegionSize", C.c_uint64), ("State", W.DWORD), ("Protect", W.DWORD), ("Type", W.DWORD)]


class PMC(C.Structure):
    _fields_ = [("cb", W.DWORD), ("PageFaultCount", W.DWORD)] + [(n, C.c_size_t) for n in (
        "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
        "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")]


k32.VirtualQueryEx.argtypes = [W.HANDLE, C.c_uint64, C.POINTER(MBI), C.c_size_t]
k32.VirtualQueryEx.restype = C.c_size_t
k32.OpenProcess.restype = W.HANDLE
psapi.GetMappedFileNameW.argtypes = [W.HANDLE, C.c_uint64, W.LPWSTR, W.DWORD]
psapi.GetProcessMemoryInfo.argtypes = [W.HANDLE, C.POINTER(PMC), W.DWORD]

MEM_COMMIT, MEM_RESERVE, MEM_FREE = 0x1000, 0x2000, 0x10000
TYPES = {0x20000: "PRIVATE", 0x40000: "MAPPED", 0x1000000: "IMAGE"}
STATES = {MEM_COMMIT: "COMMIT", MEM_RESERVE: "RESERVE"}
MB = 1024 * 1024


def find_pid(name="yeni-runtime.exe"):
    import subprocess
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        parts = [p.strip('"') for p in line.split('","')]
        if parts and parts[0].lower() == name.lower():
            return int(parts[1])
    return None


def walk(h):
    """Ayırma tabanı başına: tür, rezerve, commit, korumalar, dosya adı."""
    groups = {}
    addr, m = 0, MBI()
    while addr < 0x7FFF_FFFF_0000:
        if not k32.VirtualQueryEx(h, addr, C.byref(m), C.sizeof(m)):
            break
        if m.State != MEM_FREE:
            g = groups.get(m.AllocationBase)
            if g is None:
                g = groups[m.AllocationBase] = {"type": TYPES.get(m.Type, hex(m.Type)), "reserve": 0, "commit": 0,
                                                "protect": set(), "regions": 0, "name": ""}
                if m.Type in (0x40000, 0x1000000):
                    buf = C.create_unicode_buffer(520)
                    if psapi.GetMappedFileNameW(h, m.BaseAddress, buf, 520):
                        g["name"] = buf.value.rsplit("\\", 1)[-1]
            g["regions"] += 1
            if m.State == MEM_COMMIT:
                g["commit"] += m.RegionSize
                g["protect"].add(hex(m.Protect))
            else:
                g["reserve"] += m.RegionSize
        nxt = m.BaseAddress + m.RegionSize
        if nxt <= addr:
            break
        addr = nxt
    return groups


def private_usage(h):
    p = PMC()
    p.cb = C.sizeof(p)
    return p.PrivateUsage if psapi.GetProcessMemoryInfo(h, C.byref(p), p.cb) else 0, p.WorkingSetSize


def write(path, groups):
    rows = sorted(groups.items(), key=lambda kv: -(kv[1]["commit"] + kv[1]["reserve"]))
    with open(path, "w", encoding="utf-8") as f:
        f.write("alloc_base\ttype\tcommit_mb\treserve_mb\tregions\tprotect\tname\n")
        for base, g in rows:
            if g["commit"] + g["reserve"] < MB:
                continue
            f.write(f"{base:#x}\t{g['type']}\t{g['commit'] / MB:.1f}\t{g['reserve'] / MB:.1f}\t{g['regions']}\t{','.join(sorted(g['protect']))}\t{g['name']}\n")


def totals(groups):
    t = {}
    for g in groups.values():
        for st, v in (("COMMIT", g["commit"]), ("RESERVE", g["reserve"])):
            t[(g["type"], st)] = t.get((g["type"], st), 0) + v
    return t


def main():
    out = sys.argv[1]
    every = float(sys.argv[2]) if len(sys.argv) > 2 else 4.0
    limit = float(sys.argv[3]) if len(sys.argv) > 3 else 120.0
    os.makedirs(out, exist_ok=True)
    start = time.time()
    pid = None
    while pid is None and time.time() - start < 60:
        pid = find_pid()
        time.sleep(0.5)
    if pid is None:
        sys.exit("yeni-runtime.exe açılmadı")
    h = k32.OpenProcess(0x0400 | 0x0010, False, pid)
    t0, log, peak, last = time.time(), [], None, None
    while time.time() - t0 < limit:
        pu, ws = private_usage(h)
        if pu == 0:
            break
        a = time.time()
        g = walk(h)
        took = time.time() - a
        com_priv = sum(x["commit"] for x in g.values() if x["type"] == "PRIVATE")
        log.append(f"t={a - t0:.1f}s private_usage={pu / MB:.0f} MB ws={ws / MB:.0f} MB commit_private_walk={com_priv / MB:.0f} MB groups={len(g)} walk={took:.1f}s")
        last = (a - t0, pu, g)
        write(os.path.join(out, f"rontgen_t{int(a - t0):03d}.tsv"), g)
        if peak is None or pu >= peak[1]:
            peak = last
            write(os.path.join(out, "rontgen_tepe.tsv"), g)
        time.sleep(max(0.0, every - took))
    if last:
        write(os.path.join(out, "rontgen_son.tsv"), last[2])
    with open(os.path.join(out, "rontgen_ozet.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(log) + "\n\n")
        for name, snap in (("tepe", peak), ("son", last)):
            if not snap:
                continue
            f.write(f"[{name}] t={snap[0]:.1f}s private_usage={snap[1] / MB:.0f} MB\n")
            for (ty, st), v in sorted(totals(snap[2]).items()):
                f.write(f"  {ty:8} {st:8} {v / MB:12.1f} MB\n")
    print("\n".join(log[-3:]))


if __name__ == "__main__":
    main()
