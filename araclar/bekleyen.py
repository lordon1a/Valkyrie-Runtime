"""Bekleyen nesne: takılmada ana iş parçacığının beklediği oyun nesnesini bulur ve içini döker.

01.12: kapıdan sonra ana iş parçacığı game+0x5098940'ta [obj+0x48] sayacını bekliyor; olay [obj+0x50]
(game+0x258ae06'da yapılan event). Bu araç log'daki son INFINITE bekleme satırından olay tutamacını
ve iş parçacığını alır, o iş parçacığının yığınında [p+0x50] == tutamaç olan p'yi arar, p'nin
ilk 0x460 baytını, sanal tablosunu ve alt nesne listesini yazar. Salt okur (yığın ve bellek okuma).

Kullanım: python -I araclar/bekleyen.py <AD|auto> [tetik="STALL no present"]
"""
import ctypes as C
import ctypes.wintypes as W
import os
import re
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ornekle as O  # noqa: E402  (pid_of, LOGS, k32)

k32 = O.k32
k32.ReadProcessMemory.argtypes = [W.HANDLE, C.c_void_p, C.c_void_p, C.c_size_t, C.POINTER(C.c_size_t)]
GAME = 0x140000000


def read(h, at, n):
    buf = C.create_string_buffer(n)
    got = C.c_size_t()
    if at <= 0 or not k32.ReadProcessMemory(h, C.c_void_p(at), buf, n, C.byref(got)):
        return None
    return buf.raw[:got.value]


def q(h, at):
    b = read(h, at, 8)
    return struct.unpack("<Q", b)[0] if b and len(b) == 8 else None


def holds(h, w, handle):
    """[p+0x50] is the handle itself, or a pointer to a block that holds it in its first 0x40 bytes."""
    if w is None:
        return False
    if w == handle:
        return True
    b = read(h, w, 0x40) if w > 0x10000 else None
    return bool(b) and any(struct.unpack_from("<Q", b, i)[0] == handle for i in range(0, len(b) - 7, 8))


def name(v):
    return f"game+{v - GAME:#x}" if GAME <= v < GAME + 0x10000000 else f"{v:#x}"


class MBI(C.Structure):
    _fields_ = [("Base", C.c_uint64), ("AllocBase", C.c_uint64), ("AllocProt", W.DWORD), ("_a", W.DWORD),
                ("Size", C.c_uint64), ("State", W.DWORD), ("Protect", W.DWORD), ("Type", W.DWORD), ("_b", W.DWORD)]


def task_at(h, a):
    """game+0x4e53a50: a task holds [t+0xa8] counter pointers at [t+0x98+8i]; its own count is [t+0xb0]."""
    out = []
    for i in range(8):
        t = a - 0x98 - 8 * i
        b = read(h, t, 0x100)
        if not b:
            continue
        n = struct.unpack_from("<i", b, 0xa8)[0]
        if 0 < n <= 8 and i < n:
            vt = struct.unpack_from("<Q", b, 0)[0]
            out.append(f"    görev? {t:#x} (i={i}): sanal tablo {name(vt)}, [+0xb0] kalan = {struct.unpack_from('<i', b, 0xb0)[0]}, "
                       f"[+0xa8] bağlı = {n}, [+0xe0] durum = {b[0xe0]}, [+0xf0] = {struct.unpack_from('<I', b, 0xf0)[0]:#x}")
            for o in range(0, 0x100, 0x20):
                ws = struct.unpack_from("<4Q", b, o)
                out.append(f"      +{o:#05x}: " + " ".join(name(w) if GAME <= w < GAME + 0x10000000 else f"{w:016x}" for w in ws))
    return out


def refs(h, obj, budget_s=120.0):
    """Every committed read-write place that holds obj or obj+0x48 (a job's pointer to the counter)."""
    k32.VirtualQueryEx.argtypes = [W.HANDLE, C.c_void_p, C.c_void_p, C.c_size_t]
    k32.VirtualQueryEx.restype = C.c_size_t
    want = {obj: "nesne", obj + 0x48: "sayaç"}
    pats = {struct.pack("<Q", v): n for v, n in want.items()}
    out, at, t0, scanned = [], 0, time.time(), 0
    m = MBI()
    while time.time() - t0 < budget_s and k32.VirtualQueryEx(h, C.c_void_p(at), C.byref(m), C.sizeof(m)):
        nxt = m.Base + m.Size
        if m.State == 0x1000 and m.Protect in (0x04, 0x40):
            for off in range(0, m.Size, 1 << 22):
                b = read(h, m.Base + off, min(1 << 22, m.Size - off))
                if not b:
                    continue
                scanned += len(b)
                for pat, n in pats.items():
                    i = b.find(pat)
                    while i != -1 and len(out) < 60:
                        if i % 8 == 0:
                            a = m.Base + off + i
                            if a != obj + 0x50 and not (obj <= a < obj + 0x460):
                                ctx = read(h, a - 0x80, 0x100) or b""
                                vts = [name(struct.unpack_from("<Q", ctx, j)[0]) for j in range(0, len(ctx) - 7, 8)
                                       if GAME <= struct.unpack_from("<Q", ctx, j)[0] < GAME + 0x10000000]
                                out.append(f"  {n} işaretçisi @ {a:#x} (bölge {m.Base:#x}+{off + i:#x}); yakındaki oyun adresleri: {vts[:6]}")
                                if n == "sayaç":
                                    out += task_at(h, a)
                        i = b.find(pat, i + 1)
        if nxt <= at:
            break
        at = nxt
    return [f"\nişaret arama: {scanned >> 20} MiB tarandı, {len(out)} yer"] + out


def main():
    ad = sys.argv[1]
    tetik = sys.argv[2] if len(sys.argv) > 2 else "STALL no present"
    pid = None
    for _ in range(240):
        pid = O.pid_of()
        if pid:
            break
        time.sleep(0.5)
    if not pid:
        return
    if ad == "auto":  # a log made after this tool started (an older run's log would point at its stall)
        t_start = time.time()
        while True:
            ad = max((f for f in os.listdir(O.LOGS) if f.startswith("yr-") and f.endswith(".log")),
                 key=lambda f: os.path.getmtime(os.path.join(O.LOGS, f)))[:-4]
            if os.path.getmtime(os.path.join(O.LOGS, ad + ".log")) > t_start and os.path.getctime(os.path.join(O.LOGS, ad + ".log")) > t_start - 5:
                break
            time.sleep(1)
    log = os.path.join(O.LOGS, ad + ".log")
    text = b""
    while tetik.encode() not in text:
        if O.pid_of() != pid:
            return
        time.sleep(0.5)
        with open(log, "rb") as f:
            text = f.read()
    time.sleep(2)  # the wait lines after the stall
    with open(log, "rb") as f:
        text = f.read().decode("utf-8", "replace")
    stall_at = text.find(tetik)
    waits = re.findall(r"thread (\d+) in WaitForSingleObject on \[(0x[0-9a-f]+) \(event made at game_scarlett_master\.exe\+0x258ae06\)\] \(timeout INFINITE\)", text)
    if not waits:
        print("bekleme satırı yok")
        return
    tid, handle = int(waits[-1][0]), int(waits[-1][1], 16)
    out = [f"Bekleyen {ad}: iş parçacığı {tid}, olay tutamacı {handle:#x}"]
    h = k32.OpenProcess(0x0010 | 0x0400, False, pid)
    th = k32.OpenThread(0x0008 | 0x0002 | 0x0040, False, tid)
    buf = C.create_string_buffer(1232 + 16)
    ctx = C.addressof(buf) + (-C.addressof(buf) % 16)
    k32.SuspendThread(th)
    C.c_uint32.from_address(ctx + 0x30).value = 0x100003  # CONTROL | INTEGER
    k32.GetThreadContext(th, C.c_void_p(ctx))
    k32.ResumeThread(th)
    regs = {n: C.c_uint64.from_address(ctx + o).value for n, o in
            [("rax", 0x78), ("rcx", 0x80), ("rdx", 0x88), ("rbx", 0x90), ("rsp", 0x98), ("rbp", 0xA0), ("rsi", 0xA8), ("rdi", 0xB0),
             ("r12", 0xD8), ("r13", 0xE0), ("r14", 0xE8), ("r15", 0xF0), ("rip", 0xF8)]}
    # The handle the thread waits on now (WaitForSingleObject's argument, kept in rbx/rcx at the syscall):
    # the log's wait line can lag the stall by a second or more.
    if regs["rcx"] and regs["rcx"] < 0x1000000 and regs["rcx"] != handle:
        out.append(f"tutamaç yazmaçtan: {regs['rcx']:#x} (log satırı {handle:#x})")
        handle = regs["rcx"]
    out.append("yazmaçlar: " + " ".join(f"{k}={name(v)}" for k, v in regs.items()))
    # Page by page up to the stack's top (one read across the top fails whole).
    stack = b""
    at = regs["rsp"]
    while len(stack) < 0x10000:
        n = 0x1000 - at % 0x1000
        b = read(h, at, n)
        if not b:
            break
        stack += b
        at += n
    cands = []
    for i in range(0, len(stack) - 7, 8):
        p = struct.unpack_from("<Q", stack, i)[0]
        if p > 0x10000 and p not in cands and holds(h, q(h, p + 0x50), handle):
            cands.append(p)
    for r in ("rbx", "rsi", "rdi", "rbp", "r12", "r13", "r14", "r15"):
        p = regs[r]
        if p > 0x10000 and p not in cands and holds(h, q(h, p + 0x50), handle):
            cands.append(p)
    # Wherever the log points: every thread's stack, for a job group with a waiter (vtable slot +0x40 =
    # game+0x50989b0, the wait; counter [+0x48] with its high bit, set by the waiter).
    for t2 in O.threads(pid):
        h2 = k32.OpenThread(0x0008 | 0x0002 | 0x0040, False, t2)
        if not h2:
            continue
        k32.SuspendThread(h2)
        C.c_uint32.from_address(ctx + 0x30).value = 0x100003
        k32.GetThreadContext(h2, C.c_void_p(ctx))
        k32.ResumeThread(h2)
        sp = C.c_uint64.from_address(ctx + 0x98).value
        at2, st2 = sp, b""
        while sp and len(st2) < 0x10000:
            n2 = 0x1000 - at2 % 0x1000
            b2 = read(h, at2, n2)
            if not b2:
                break
            st2 += b2
            at2 += n2
        for i in range(0, len(st2) - 7, 8):
            pp = struct.unpack_from("<Q", st2, i)[0]
            if pp <= 0x10000 or pp in cands or pp >= 0x7ff000000000:
                continue
            vt = q(h, pp)
            if vt and GAME <= vt < GAME + 0x10000000 and q(h, vt + 0x40) == GAME + 0x50989b0:
                w = read(h, pp + 0x48, 4)
                if w and struct.unpack("<I", w)[0] & 0x80000000:
                    cands.append(pp)
                    out.append(f"bekleyenli grup {pp:#x} iş parçacığı {t2} yığınında")
    out.append(f"aday nesneler ([p+0x50] tutamaç ya da onu tutan blok): {[hex(p) for p in cands]}")
    for p in cands[:3]:
        body = read(h, p, 0x460) or b""
        out.append(f"\n== nesne {p:#x}: sanal tablo {name(q(h, p) or 0)}, sayaç [+0x48] = {struct.unpack_from('<I', body, 0x48)[0]:#x}")
        for o in range(0, len(body), 0x20):
            ws = struct.unpack_from("<4Q", body.ljust(o + 0x20, b"\0"), o)
            if any(ws):
                out.append(f"  +{o:#05x}: " + " ".join(name(w) if GAME <= w < GAME + 0x10000000 else f"{w:016x}" for w in ws))
        n = struct.unpack_from("<I", body, 0x44c)[0] if len(body) >= 0x450 else 0
        lst = q(h, p + 0x450)
        out.append(f"  alt nesne sayısı [+0x44c] = {n}, liste [+0x450] = {lst and hex(lst)}")
        for k in range(min(n, 16)):
            c = q(h, (lst or 0) + 8 * k)
            if c:
                cb = read(h, c, 0x60) or b""
                out.append(f"    alt {k}: {c:#x} vt {name(q(h, c) or 0)} [+0x48]={struct.unpack_from('<I', cb, 0x48)[0] if len(cb) >= 0x4c else '?'}")
    # The frame's job root (game+0x3d9731c passes [game+0x93f3628] to game+0x3d97350, which waits on it):
    # dumped whichever wait the stall shows.
    root = q(h, GAME + 0x93f3628)
    out.append(f"kare iş kökü [game+0x93f3628] = {root and hex(root)}")
    if root and root not in cands:
        cands.insert(0, root)
    if cands:
        o = cands[0]
        def dump(title, at, n):
            b = read(h, at, n) or b""
            out.append(f"\n== {title} {at:#x}")
            for k in range(0, len(b), 0x20):
                ws = struct.unpack_from("<4Q", b.ljust(k + 0x20, b"\0"), k)
                if any(ws):
                    out.append(f"  +{k:#05x}: " + " ".join(name(w) if GAME <= w < GAME + 0x10000000 else f"{w:016x}" for w in ws))
        dump("zamanlayıcı game+0x71bfd00", GAME + 0x71bfd00, 0x800)
        for off in (0x70, 0xa0, 0x88, 0xb8, 0xc0, 0xe8):
            pp = q(h, o + off)
            if pp and pp > 0x10000:
                dump(f"grup [+{off:#x}] ->", pp, 0x200)
        arr, cnt = q(h, o + 0x40), (q(h, o + 0x28) or 0) & 0xffff  # game+0x4f4b630: task i = [[g+0x40]+8i]
        out.append(f"\n== grubun görevleri: {cnt} (dizi {arr and hex(arr)}), kalan [+0xb0] = {(q(h, o + 0xb0) or 0) & 0xffffffff}")
        for k in range(min(cnt, 200)):
            t = q(h, (arr or 0) + 8 * k)
            b = read(h, t, 0x100) if t else None
            if not b:
                continue
            f0 = struct.unpack_from("<I", b, 0xf0)[0]
            if f0 not in (0, 1, 2):  # game+0x500a0f0 writes 1 (ready) or 2 (waits on predecessors) each frame
                bb = read(h, t, 0x200) or b""
                out.append(f"  !! görev {k} {t:#x} [+0xf0]={f0:#x} öncül [+0xc9]={b[0xc9]} [+0xca]={b[0xca]} [+0xcb]={b[0xcb]} [+0xcc]={b[0xcc]} durum [+0xe0]={b[0xe0]} [+0xf5..f7]={b[0xf5]},{b[0xf6]},{b[0xf7]}")
                for o2 in range(0, len(bb), 0x20):
                    ws = struct.unpack_from("<4Q", bb.ljust(o2 + 0x20, bytes(1)), o2)
                    out.append(f"      +{o2:#05x}: " + " ".join(name(w) if GAME <= w < GAME + 0x10000000 else f"{w:016x}" for w in ws))
            succ = [hex(struct.unpack_from("<Q", b, 0x78 + 8 * j)[0]) for j in range(min(b[0x72], 4))]
            out.append(f"  {k:2} {t:#x} vt {name(struct.unpack_from('<Q', b, 0)[0])} önündeki [+8]={struct.unpack_from('<H', b, 8)[0]} "
                       f"kuyruk [+0xb]={b[0xb]} durum [+0xe0]={b[0xe0]} [+0xf0]={struct.unpack_from('<I', b, 0xf0)[0]:#x} "
                       f"[+0x70]={struct.unpack_from('<H', b, 0x70)[0]} ardıl [+0x72]={b[0x72]} {succ} işlev? {name(struct.unpack_from('<Q', b, 0x10)[0])} {name(struct.unpack_from('<Q', b, 0x18)[0])}")
        out += refs(h, o)
    # Every thread's last error (TEB+0x68) and registers: a thread retrying a failed call sleeps with it.
    nt = C.WinDLL("ntdll")

    class TBI(C.Structure):
        _fields_ = [("ExitStatus", C.c_long), ("TebBaseAddress", C.c_void_p), ("Pid", C.c_void_p), ("Tid", C.c_void_p),
                    ("Affinity", C.c_void_p), ("Priority", C.c_long), ("BasePriority", C.c_long)]
    out.append("\n== son hatalar (TEB+0x68), sıfır olmayanlar")
    for t2 in O.threads(pid):
        h2 = k32.OpenThread(0x0040 | 0x0008 | 0x0002, False, t2)
        if not h2:
            continue
        tbi = TBI()
        if nt.NtQueryInformationThread(C.c_void_p(h2), 0, C.byref(tbi), C.sizeof(tbi), None) != 0 or not tbi.TebBaseAddress:
            continue
        le = read(h, tbi.TebBaseAddress + 0x68, 4)
        k32.SuspendThread(h2)
        C.c_uint32.from_address(ctx + 0x30).value = 0x100003
        k32.GetThreadContext(h2, C.c_void_p(ctx))
        k32.ResumeThread(h2)
        rr = {n: C.c_uint64.from_address(ctx + o).value for n, o in [("rbx", 0x90), ("rsi", 0xA8), ("rdi", 0xB0), ("r12", 0xD8), ("r14", 0xE8), ("rsp", 0x98)]}
        sp = rr["rsp"]
        st = b""
        while len(st) < 0x4000:
            n3 = 0x1000 - (sp + len(st)) % 0x1000
            b3 = read(h, sp + len(st), n3)
            if not b3:
                break
            st += b3
        rets = [name(struct.unpack_from("<Q", st, i)[0]) for i in range(0, len(st) - 7, 8)
                if GAME <= struct.unpack_from("<Q", st, i)[0] < GAME + 0x10000000][:6]
        if le and struct.unpack("<I", le)[0]:
            out.append(f"  iş parçacığı {t2}: son hata {struct.unpack('<I', le)[0]} " + " ".join(f"{k}={v:#x}" for k, v in rr.items()) + f" yığında {rets}")
    res = os.path.join(O.LOGS, ad + ".bekleyen.txt")
    with open(res, "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")
    print(res)


if __name__ == "__main__":
    main()
