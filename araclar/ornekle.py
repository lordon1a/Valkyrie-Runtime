"""Örnekleyici: koşan sürecin bütün iş parçacıklarının komut adreslerini (RIP) saniyede ~200 kez
yoklar, modül+offset'e göre sayar. Ne için: takılmada hangi kodun işlemci yaktığını görmek
(tek STALL dökümü tek an gösteriyor; 01.12 0407'de kapı karesinden sonra 30 s kare yok, bekçi çöktü).

Salt okur: iş parçacığını çok kısa askıya alır, bağlamını okur, bırakır (SuspendThread +
GetThreadContext + ResumeThread). Bellek yazmaz.

Kullanım:
  python -I araclar/ornekle.py <AD> [tetik=STALL no present] [süre_s=12]
    logs/<AD>.log'da tetik satırı görülünce süre boyunca örnekler; logs/<AD>.ornek.txt'ye yazar.
"""
import ctypes as C
import ctypes.wintypes as W
import collections
import os
import subprocess
import sys
import time

LOGS = r"C:\CLLL\.calisma\nr-run\logs"
k32 = C.WinDLL("kernel32", use_last_error=True)
psapi = C.WinDLL("psapi", use_last_error=True)
TH32CS_SNAPTHREAD = 4
CONTEXT_CONTROL = 0x100001
CONTEXT_INTEGER = 0x100002


class TE32(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("th32ThreadID", W.DWORD), ("th32OwnerProcessID", W.DWORD),
                ("tpBasePri", W.LONG), ("tpDeltaPri", W.LONG), ("dwFlags", W.DWORD)]


k32.OpenThread.restype = W.HANDLE
k32.OpenProcess.restype = W.HANDLE
k32.CreateToolhelp32Snapshot.restype = W.HANDLE


def pid_of(name="yeni-runtime"):
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}.exe", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    for line in out.splitlines():
        p = [x.strip('"') for x in line.split('","')]
        if len(p) > 1 and p[0].lower().startswith(name):
            return int(p[1])
    return None


def threads(pid):
    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)
    te = TE32()
    te.dwSize = C.sizeof(te)
    out = []
    ok = k32.Thread32First(snap, C.byref(te))
    while ok:
        if te.th32OwnerProcessID == pid:
            out.append(te.th32ThreadID)
        ok = k32.Thread32Next(snap, C.byref(te))
    k32.CloseHandle(snap)
    return out


def modules(h):
    arr = (C.c_void_p * 2048)()
    need = W.DWORD()
    psapi.EnumProcessModulesEx(h, arr, C.sizeof(arr), C.byref(need), 3)
    n = need.value // C.sizeof(C.c_void_p)
    out = []
    name = C.create_unicode_buffer(520)

    class MI(C.Structure):
        _fields_ = [("base", C.c_void_p), ("size", W.DWORD), ("entry", C.c_void_p)]

    for i in range(min(n, 2048)):
        if not arr[i]:
            continue
        psapi.GetModuleBaseNameW(h, C.c_void_p(arr[i]), name, 520)
        mi = MI()
        psapi.GetModuleInformation(h, C.c_void_p(arr[i]), C.byref(mi), C.sizeof(mi))
        out.append((arr[i], arr[i] + mi.size, name.value))
    return out


def where(rip, mods):
    for b, e, n in mods:
        if b <= rip < e:
            return f"{n}+{rip - b:#x}"
    # The game's image is mapped by the runtime at its preferred base, not by the loader.
    if GAME_BASE <= rip < GAME_BASE + GAME_SIZE:
        return f"game_scarlett_master.exe+{rip - GAME_BASE:#x}"
    return f"{rip:#x}"


GAME_BASE, GAME_SIZE = 0x140000000, 0x10000000


def main():
    ad = sys.argv[1]
    tetik = sys.argv[2] if len(sys.argv) > 2 else "STALL no present"
    sure = float(sys.argv[3]) if len(sys.argv) > 3 else 12.0
    pid = None
    for _ in range(240):
        pid = pid_of()
        if pid:
            break
        time.sleep(0.5)
    if not pid:
        return
    if ad == "auto":  # the newest run's log (started after this sampler)
        time.sleep(3)
        ad = max((f for f in os.listdir(LOGS) if f.startswith("yr-") and f.endswith(".log")), key=lambda f: os.path.getmtime(os.path.join(LOGS, f)))[:-4]
    log = os.path.join(LOGS, ad + ".log")
    pos = 0
    seen = False
    while not seen:
        if pid_of() != pid:
            return
        try:
            with open(log, "rb") as f:
                f.seek(pos)
                chunk = f.read()
                pos += len(chunk)
            if tetik.encode() in chunk:
                seen = True
        except OSError:
            pass
        time.sleep(0.5)
    h = k32.OpenProcess(0x0400 | 0x0010, False, pid)
    mods = modules(h)
    buf = C.create_string_buffer(1232 + 16)
    ctx = C.addressof(buf) + (-C.addressof(buf) % 16)
    by_thread = collections.defaultdict(collections.Counter)
    samples = collections.Counter()
    t0 = time.time()
    handles = {}
    while time.time() - t0 < sure:
        for tid in threads(pid):
            th = handles.get(tid)
            if th is None:
                th = k32.OpenThread(0x0002 | 0x0008 | 0x0040, False, tid)  # suspend/resume, get context, query
                handles[tid] = th
            if not th:
                continue
            if k32.SuspendThread(th) == 0xFFFFFFFF:
                continue
            C.c_uint32.from_address(ctx + 0x30).value = CONTEXT_CONTROL
            ok = k32.GetThreadContext(th, C.c_void_p(ctx))
            rip = C.c_uint64.from_address(ctx + 0xF8).value if ok else 0
            k32.ResumeThread(th)
            if rip:
                w = where(rip, mods)
                by_thread[tid][w] += 1
                samples[tid] += 1
        time.sleep(0.005)
    with open(os.path.join(LOGS, ad + ".ornek.txt"), "w", encoding="utf-8") as f:
        f.write(f"Örnekleyici {ad}: tetik '{tetik}', {sure:.0f} s\n")
        # A thread that is not waiting: its samples spread over its own code, not one wait address.
        busy = []
        for tid, c in by_thread.items():
            top, n = c.most_common(1)[0]
            waiting = top.startswith(("ntdll.dll+", "win32u.dll+")) and n > 0.9 * samples[tid]
            if not waiting:
                busy.append((tid, c))
        f.write(f"{len(by_thread)} iş parçacığı, {len(busy)} tanesi beklemede değil\n")
        for tid, c in sorted(busy, key=lambda x: -sum(x[1].values())):
            f.write(f"\n== thread {tid}: {samples[tid]} örnek\n")
            for w, n in c.most_common(15):
                f.write(f"  {n:6} {100 * n / samples[tid]:5.1f}%  {w}\n")
    print(os.path.join(LOGS, ad + ".ornek.txt"))


if __name__ == "__main__":
    main()
