"""Koşu özeti ve karşılaştırma: oyun logu + dış ölçer (olcer.tsv) tek tabloda.

Neden: 30.11'de bir donmanın sebebini log'u elle grep'leyerek ve dört deneme koşusuyla aradık. Bu araç
her koşu için aynı soruları tek bakışta cevaplar: yükleyici ne zaman başladı, kart süresi ne zaman
patladı, o anda RAM/sayfalama/kart belleği ne durumdaydı.

Kullanım:
  python -I araclar/ozet.py yr-1130-1834              # bir koşu: zaman çizelgesi + donma penceresi
  python -I araclar/ozet.py yr-1130-1821 yr-1130-1834 # iki koşu yan yana (özet satırları)
  python -I araclar/ozet.py son                       # en son koşu
Logs: C:\\CLLL\\.calisma\\nr-run\\logs\\<AD>.log ve <AD>.olcer.tsv (varsa).
"""
import math
import os
import re
import sys

LOGS = r"C:\CLLL\.calisma\nr-run\logs"
STEP = 10  # zaman çizelgesi aralığı (s)

SEC = re.compile(r"^sec (\d+): (\d+) frames, frame ms median ([\d.]+)[^,]*, card ms median ([\d.]+)")
OURS = re.compile(r"ours ms/frame \[gfx ([\d.]+)\]")
WAITED = re.compile(r"stream: wire lock waited, microseconds (\d+)")
TOTALS = re.compile(r"^totals: ([\d.]+) s, present (\d+)")
REQ = re.compile(r"stream: requests=(\d+)")
LOAD = re.compile(r"^load: ([\d.]+) s in loop; required A/B/C objects (\d+)/(\d+)/(\d+).*?steps (\d+)")
SLOW = re.compile(r"^gfx: a submission took (\d+) ms on the card")
EVENT = re.compile(r"^OLAY \[([^\]]+)\] (.*)")


def latest():
    names = [f[:-4] for f in os.listdir(LOGS) if f.startswith("yr-") and f.endswith(".log")]
    return max(names, key=lambda n: os.path.getmtime(os.path.join(LOGS, n + ".log")))


def read_log(ad):
    sec, totals, load, slow, events = {}, [], [], [], []
    with open(os.path.join(LOGS, ad + ".log"), encoding="utf-8", errors="replace") as f:
        for line in f:
            if line.startswith("sec "):
                m = SEC.match(line)
                if m:
                    o, w = OURS.search(line), WAITED.search(line)
                    sec[int(m[1])] = dict(frames=int(m[2]), frame_ms=float(m[3]), card_ms=float(m[4]),
                                          ours_ms=float(o[1]) if o else math.nan,
                                          lock_wait_s=int(w[1]) / 1e6 if w else 0.0)
            elif line.startswith("totals: "):
                m, r = TOTALS.match(line), REQ.search(line)
                if m:
                    totals.append((float(m[1]), int(m[2]), int(r[1]) if r else 0))
            elif line.startswith("load: "):
                m = LOAD.match(line)
                if m:
                    load.append((float(m[1]), int(m[2]) + int(m[3]) + int(m[4]), int(m[5])))
            elif line.startswith("gfx: a submission took"):
                m = SLOW.match(line)
                if m:
                    slow.append(int(m[1]))
            elif line.startswith("OLAY"):
                m = EVENT.match(line)
                if m:
                    events.append((m[1], m[2][:120]))
    return sec, totals, load, slow, events


def read_olcer(ad):
    p = os.path.join(LOGS, ad + ".olcer.tsv")
    if not os.path.exists(p):
        return []
    rows = []
    with open(p, encoding="utf-8") as f:
        head = f.readline().rstrip("\n").split("\t")
        for line in f:
            v = line.rstrip("\n").split("\t")
            if len(v) == len(head):
                rows.append({k: float(x) for k, x in zip(head, v)})
    return rows


def at(rows, t, key):
    """The ölçer value nearest to second t."""
    if not rows:
        return math.nan
    return min(rows, key=lambda r: abs(r["t"] - t)).get(key, math.nan)


def loader_start(load):
    """First second the loader takes steps."""
    return next((t for t, _, steps in load if steps > 0), math.nan)


def stall(sec):
    """First second whose card time per frame passes 1 s, and the last second with a frame."""
    first = next((s for s in sorted(sec) if sec[s]["card_ms"] > 1000), math.nan)
    last = max((s for s in sec if sec[s]["frames"] > 0), default=math.nan)
    return first, last


def f(x, w=7, d=0):
    return f"{'-':>{w}}" if x is None or (isinstance(x, float) and math.isnan(x)) else f"{x:>{w}.{d}f}"


def summary(ad):
    sec, totals, load, slow, events = read_log(ad)
    ol = read_olcer(ad)
    first, last = stall(sec)
    end = totals[-1] if totals else (math.nan, 0, 0)
    req_at = lambda t: max((r for tt, _, r in totals if tt <= t), default=0)
    return dict(ad=ad, dur=end[0], frames=end[1], requests=max((r for _, _, r in totals), default=0), loader=loader_start(load),
                card_over_1s=first, last_frame=last, slow_subs=len(slow), worst_sub_ms=max(slow, default=0),
                req_145=req_at(145), events=events, sec=sec, load=load, ol=ol, totals=totals,
                peak_priv=max((r["priv_mb"] for r in ol), default=math.nan),
                min_avail=min((r["avail_mb"] for r in ol), default=math.nan),
                peak_pout=max((r["pages_out_s"] for r in ol), default=math.nan),
                peak_pin=max((r["pages_in_s"] for r in ol), default=math.nan),
                peak_glocal=max((r["gpu_local_mb"] for r in ol), default=math.nan),
                peak_gshared=max((r["gpu_shared_mb"] for r in ol), default=math.nan))


def timeline(s):
    sec, ol, load, totals = s["sec"], s["ol"], s["load"], s["totals"]
    print(f"\n== {s['ad']}: zaman çizelgesi ({STEP} s)")
    print("    t  kare  kare_ms  kart_ms  bizim_ms  kilit_s  yük.adım  istek   priv  boşRAM  sayfaIn sayfaOut  kartYerel kartPC  3D%  cmp%  copy%")
    top = int(max(sec, default=0))
    for t in range(STEP, top + 1, STEP):
        win = [sec[x] for x in range(t - STEP + 1, t + 1) if x in sec]
        frames = sum(w["frames"] for w in win)
        fm = max((w["frame_ms"] for w in win), default=math.nan)
        cm = max((w["card_ms"] for w in win), default=math.nan)
        om = sum(w["ours_ms"] for w in win if not math.isnan(w["ours_ms"])) / max(len(win), 1)
        lw = sum(w["lock_wait_s"] for w in win)
        steps = max((st for tt, _, st in load if tt <= t), default=0)
        req = max((r for tt, _, r in totals if tt <= t), default=0)
        print(f"{t:5d} {frames:5d} {f(fm,8)} {f(cm,8)} {f(om,9)} {f(lw,8,1)} {steps:9d} {req:6d} "
              f"{f(at(ol,t,'priv_mb'),6)} {f(at(ol,t,'avail_mb'),7)} {f(at(ol,t,'pages_in_s'),8)} {f(at(ol,t,'pages_out_s'),8)} "
              f"{f(at(ol,t,'gpu_local_mb'),10)} {f(at(ol,t,'gpu_shared_mb'),6)} {f(at(ol,t,'eng_3d'),4)} {f(at(ol,t,'eng_compute'),5)} {f(at(ol,t,'eng_copy'),6)}")


def stall_window(s):
    first = s["card_over_1s"]
    if math.isnan(first):
        print("\nKart süresi 1 s'yi hiç geçmedi.")
        return
    print(f"\n== Donma penceresi: kart süresi {first} s'de 1 s'yi geçti; son kare {s['last_frame']} s")
    lo = max(int(first) - 20, 0)
    ol = [r for r in s["ol"] if lo <= r["t"] <= first + 10]
    if not ol:
        print("(ölçer verisi yok: bu koşu olcer.tsv'den önce)")
        return
    print("    t   priv  boşRAM  sayfaIn sayfaOut  kartYerel kartPC  3D%  cmp%  copy%  diskMB/s")
    for r in ol:
        print(f"{r['t']:5.0f} {f(r['priv_mb'],6)} {f(r['avail_mb'],7)} {f(r['pages_in_s'],8)} {f(r['pages_out_s'],8)} "
              f"{f(r['gpu_local_mb'],10)} {f(r['gpu_shared_mb'],6)} {f(r['eng_3d'],4)} {f(r['eng_compute'],5)} {f(r['eng_copy'],6)} {f(r['disk_read_mbs'],8,1)}")
    # Tanı: kuralla, tahmin değil; eşikler satırın başında.
    pin = max((r["pages_in_s"] for r in ol), default=0)
    pout = max((r["pages_out_s"] for r in ol), default=0)
    avail = min((r["avail_mb"] for r in ol), default=math.nan)
    busy = max((max(r["eng_3d"], r["eng_compute"]) for r in ol), default=0)
    print("\nTanı (kurallar):")
    print(f"  - boş RAM en az {f(avail,0)} MB" + ("  -> RAM tükenmiş (<500 MB)" if avail < 500 else ""))
    print(f"  - sayfa giriş/çıkış en çok {f(pin,0)} / {f(pout,0)} sayfa/s" + ("  -> disk sayfalaması var (>1000/s)" if max(pin, pout) > 1000 else ""))
    print(f"  - kart motorları (3D+compute) en çok %{f(busy,0)}" + ("  -> kart çalışmıyor, bekliyor (<%30)" if busy < 30 else "  -> kart gerçekten çalışıyor"))


SUM_KEYS = [("dur", "süre s"), ("frames", "kare"), ("requests", "istek"), ("req_145", "istek@145"), ("loader", "yükleyici başl. s"),
            ("card_over_1s", "kart>1s ilk s"), ("last_frame", "son kare s"), ("slow_subs", "yavaş gönderim"), ("worst_sub_ms", "en kötü ms"),
            ("peak_priv", "tepe priv MB"), ("min_avail", "en az boş RAM"), ("peak_pin", "tepe sayfaIn/s"), ("peak_pout", "tepe sayfaOut/s"),
            ("peak_glocal", "tepe kart yerel"), ("peak_gshared", "tepe kart PC")]


def compare(runs):
    print("\n" + " " * 18 + "".join(f"{s['ad']:>16}" for s in runs))
    for k, name in SUM_KEYS:
        print(f"{name:<18}" + "".join(f(s[k], 16, 0) if isinstance(s[k], float) else f"{s[k]:>16}" for s in runs))
    for s in runs:
        if s["events"]:
            print(f"\n{s['ad']} olaylar: " + "; ".join(f"[{k}] {v}" for k, v in s["events"][:4]))


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ads = [latest() if a == "son" else a for a in (sys.argv[1:] or ["son"])]
    runs = [summary(a) for a in ads]
    compare(runs)
    if len(runs) == 1:
        timeline(runs[0])
        stall_window(runs[0])


if __name__ == "__main__":
    main()
