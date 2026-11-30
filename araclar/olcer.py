"""Dış ölçer: yeni-runtime.exe'yi saniyede bir Windows'un kendi sayaçlarıyla ölçer (oyuna dokunmaz).

Neden: 30.11 koşularında donmanın sebebini (RAM mı, VRAM mı, sayfalama mı) dört deneme koşusuyla
tahmin ettik. Bu sayaçlar tek koşuda doğrudan söyler:
  - pages_in / pages_out: diskten okunan / diske yazılan sayfa/sn (gerçek sayfalama, sabit hata)
  - gpu_local / gpu_shared: oyunun kartın kendi belleğinde ve PC belleğinde tuttuğu (WDDM'in gözüyle)
  - eng_3d / eng_compute / eng_copy: kartın motorları ne kadar meşgul (%)
Sayaç adları İngilizce verilir (PdhAddEnglishCounterW): Türkçe Windows'ta da çalışır.

Kullanım: python -I araclar/olcer.py <çıktı.tsv> [süreç adı, varsayılan yeni-runtime]
Süreç çıkınca kendisi biter. kosu.sh her koşuda başlatır: logs/<AD>.olcer.tsv
"""
import ctypes
import ctypes.wintypes as wt
import subprocess
import sys
import time

pdh = ctypes.WinDLL("pdh.dll")
PDH_FMT_DOUBLE = 0x200
PDH_FMT_NOCAP100 = 0x8000
PDH_MORE_DATA = 0x800007D2


class Value(ctypes.Structure):
    _fields_ = [("status", wt.DWORD), ("pad", wt.DWORD), ("value", ctypes.c_double)]


class Item(ctypes.Structure):
    _fields_ = [("name", ctypes.c_wchar_p), ("v", Value)]


def pid_of(name):
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}.exe", "/FO", "CSV", "/NH"],
                         capture_output=True, text=True).stdout
    for line in out.splitlines():
        parts = [p.strip('"') for p in line.split('","')]
        if len(parts) > 1 and parts[0].lower().startswith(name.lower()):
            return int(parts[1])
    return None


class Query:
    def __init__(self):
        self.q = wt.HANDLE()
        if pdh.PdhOpenQueryW(None, None, ctypes.byref(self.q)):
            raise SystemExit("PdhOpenQuery failed")
        self.c = {}

    def add(self, key, path):
        h = wt.HANDLE()
        if pdh.PdhAddEnglishCounterW(self.q, path, None, ctypes.byref(h)) == 0:
            self.c[key] = h

    def collect(self):
        pdh.PdhCollectQueryData(self.q)

    def items(self, key):
        """(instance, value) pairs of a wildcard counter."""
        h = self.c.get(key)
        if h is None:
            return []
        size, count = wt.DWORD(0), wt.DWORD(0)
        r = pdh.PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, ctypes.byref(size), ctypes.byref(count), None) & 0xFFFFFFFF
        if r != PDH_MORE_DATA or size.value == 0:
            return []
        buf = (ctypes.c_byte * size.value)()
        if pdh.PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, ctypes.byref(size), ctypes.byref(count), buf):
            return []
        arr = ctypes.cast(buf, ctypes.POINTER(Item))
        return [(arr[i].name or "", arr[i].v.value) for i in range(count.value) if arr[i].v.status in (0, 1)]

    def one(self, key):
        it = self.items(key)
        return it[0][1] if it else float("nan")


def main():
    out = sys.argv[1]
    name = sys.argv[2] if len(sys.argv) > 2 else "yeni-runtime"
    pid = None
    for _ in range(240):  # en çok 2 dk süreç bekler
        pid = pid_of(name)
        if pid:
            break
        time.sleep(0.5)
    if not pid:
        return
    q = Query()
    p = f"\\Process({name})"
    q.add("priv", p + "\\Private Bytes")
    q.add("ws", p + "\\Working Set")
    q.add("faults", p + "\\Page Faults/sec")
    q.add("avail", "\\Memory\\Available MBytes")
    q.add("commit", "\\Memory\\Committed Bytes")
    q.add("pin", "\\Memory\\Pages Input/sec")
    q.add("pout", "\\Memory\\Pages Output/sec")
    q.add("gded", "\\GPU Process Memory(*)\\Dedicated Usage")
    q.add("gshr", "\\GPU Process Memory(*)\\Shared Usage")
    q.add("gloc", "\\GPU Process Memory(*)\\Local Usage")
    q.add("gnon", "\\GPU Process Memory(*)\\Non Local Usage")
    q.add("aded", "\\GPU Adapter Memory(*)\\Dedicated Usage")
    q.add("eng", "\\GPU Engine(*)\\Utilization Percentage")
    q.add("disk", "\\PhysicalDisk(_Total)\\Disk Read Bytes/sec")
    tag = f"pid_{pid}_"
    cols = ["t", "priv_mb", "ws_mb", "faults_s", "avail_mb", "commit_mb", "pages_in_s", "pages_out_s",
            "gpu_local_mb", "gpu_nonlocal_mb", "gpu_ded_mb", "gpu_shared_mb", "adapter_ded_mb",
            "eng_3d", "eng_compute", "eng_copy", "disk_read_mbs"]
    MB = 1 << 20
    q.collect()
    t0 = time.time()
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\t".join(cols) + "\n")
        while pid_of(name) == pid:
            time.sleep(1.0)
            q.collect()

            def ours(key):
                return sum(v for n, v in q.items(key) if n.startswith(tag))

            eng = {"3D": 0.0, "Compute": 0.0, "Copy": 0.0}
            for n, v in q.items("eng"):
                if n.startswith(tag):
                    for k in eng:
                        if n.endswith("engtype_" + k) or ("engtype_" + k + "_") in n:
                            eng[k] = max(eng[k], v)  # the busiest engine of the type (instances do not add up)
            adapter = max((v for _, v in q.items("aded")), default=0.0)
            row = [time.time() - t0, q.one("priv") / MB, q.one("ws") / MB, q.one("faults"), q.one("avail"),
                   q.one("commit") / MB, q.one("pin"), q.one("pout"), ours("gloc") / MB, ours("gnon") / MB,
                   ours("gded") / MB, ours("gshr") / MB, adapter / MB, eng["3D"], eng["Compute"], eng["Copy"],
                   q.one("disk") / MB]
            f.write("\t".join(f"{x:.1f}" for x in row) + "\n")
            f.flush()


if __name__ == "__main__":
    main()
