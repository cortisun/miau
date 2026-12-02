"""Analysis of the sampler's raw stacks: `pilhas.py <file.pilhas> <exe> [cmd ...]`.

Commands:
  threads                    CPU per thread, in ms per frame
  top <thread|all> [n]       inclusive and exclusive functions
  callers <substr> [thread]  call chains leading into a function
  callees <substr> [thread]  what a function spends its time in
Frames per second for ms/frame: environment FPS (default 12).
"""
import ctypes, ctypes.wintypes as wt, os, sys, collections, re

CLOCK = float(os.environ.get("GHZ", "4.0")) * 1e9
FPS = float(os.environ.get("FPS", "12"))

dbg = ctypes.WinDLL("dbghelp.dll")
H = ctypes.c_void_p(0x5151)


class SYMBOL_INFOW(ctypes.Structure):
    _fields_ = [("SizeOfStruct", wt.ULONG), ("TypeIndex", wt.ULONG), ("Reserved", ctypes.c_ulonglong * 2),
                ("Index", wt.ULONG), ("Size", wt.ULONG), ("ModBase", ctypes.c_ulonglong), ("Flags", wt.ULONG),
                ("Value", ctypes.c_ulonglong), ("Address", ctypes.c_ulonglong), ("Register", wt.ULONG),
                ("Scope", wt.ULONG), ("Tag", wt.ULONG), ("NameLen", wt.ULONG), ("MaxNameLen", wt.ULONG),
                ("Name", ctypes.c_wchar * 1024)]


class LINE(ctypes.Structure):
    _fields_ = [("SizeOfStruct", wt.DWORD), ("Key", ctypes.c_void_p), ("LineNumber", wt.DWORD),
                ("FileName", ctypes.c_wchar_p), ("Address", ctypes.c_ulonglong)]


def load(path, exe):
    mods, names, samples, secs, ticks = {}, {}, [], 0, 0
    for line in open(path, encoding="utf8", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "S":
            secs = float(p[1])
            ticks = int(p[2]) if len(p) > 2 else 0
        elif p[0] == "M":
            mods[int(p[1], 16)] = p[2] if len(p) > 2 else "?"
        elif p[0] == "T":
            names[int(p[1])] = " ".join(p[2:])
        else:
            samples.append((int(p[0]), int(p[1]), [int(a, 16) for a in p[2:]]))
    dbg.SymSetOptions(0x2 | 0x10)
    dbg.SymInitializeW(H, ctypes.c_wchar_p(os.path.dirname(exe)), False)
    exe_base = next((b for b, n in mods.items() if n.lower() == os.path.basename(exe).lower()), None)
    dbg.SymLoadModuleExW.restype = ctypes.c_ulonglong
    sysdir = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
    for b, n in mods.items():
        path = exe if b == exe_base else os.path.join(sysdir, n)
        if os.path.exists(path):
            dbg.SymLoadModuleExW(H, None, ctypes.c_wchar_p(path), None, ctypes.c_ulonglong(b), 0, None, 0)
    # A sample stands for one tick of running; one caught waiting counts nothing.
    global TICK
    TICK = secs / max(ticks, 1)
    kept = []
    for tid, w, fr in samples:
        leaf = name(mods, fr[0], False) if fr else ""
        if WAIT.search(leaf):
            continue
        kept.append((tid, 1, fr))
    return mods, names, kept, secs


_cache = {}
TICK = 0.001
WAIT = re.compile(r"Wait|Delay|RemoveIoCompletion|SignalAndWait|ReplyWaitReceive|Sleep|AlertByThreadId|NtYield|SwitchToThread|GetMessage|MsgWait")


def module_of(mods, a):
    best = None
    for b in mods:
        if b <= a and (best is None or b > best):
            best = b
    return best


def name(mods, a, ret):
    key = (a, ret)
    if key in _cache:
        return _cache[key]
    q = a - 1 if ret else a
    s = SYMBOL_INFOW()
    s.SizeOfStruct = 88
    s.MaxNameLen = 1000
    disp = ctypes.c_ulonglong()
    if dbg.SymFromAddrW(H, ctypes.c_ulonglong(q), ctypes.byref(disp), ctypes.byref(s)):
        n = s.Name[: s.NameLen]
        n = re.sub(r"<[^<>]*>", "", n)
        n = re.sub(r"<[^<>]*>", "", n)
        n = re.sub(r"<[^<>]*>", "", n)
        n = n.replace("::closure$0", "{c}").replace("::closure_env$0", "")
    else:
        b = module_of(mods, a)
        n = f"{mods.get(b, '?')}+{a - b:#x}" if b else f"?{a:#x}"
        # The title's own code: one name for it, its functions are unnamed.
        if b and mods.get(b, "").startswith("victory-image"):
            n = "[codigo do jogo]"
    _cache[key] = n
    return n


def line(a, ret):
    q = a - 1 if ret else a
    l = LINE()
    l.SizeOfStruct = ctypes.sizeof(LINE)
    d = wt.DWORD()
    if dbg.SymGetLineFromAddrW64(H, ctypes.c_ulonglong(q), ctypes.byref(d), ctypes.byref(l)) and l.FileName:
        f = l.FileName.replace("\\", "/").split("/")
        return f"{'/'.join(f[-2:])}:{l.LineNumber}"
    return ""


def frames_named(mods, s):
    return [name(mods, a, i > 0) for i, a in enumerate(s[2])]


def ms(w, secs):
    return w * TICK / (secs * FPS) * 1000


def pick(samples, names, which):
    if which in (None, "all"):
        return samples
    if which.isdigit():
        return [s for s in samples if s[0] == int(which)]
    return [s for s in samples if which in names.get(s[0], "")]


def main():
    path, exe, cmd = sys.argv[1], sys.argv[2], sys.argv[3:] or ["threads"]
    mods, names, samples, secs = load(path, exe)
    if cmd[0] == "threads":
        by = collections.Counter()
        for s in samples:
            by[s[0]] += s[1]
        tot = sum(by.values())
        print(f"{len(samples)} amostras, {secs:.0f} s, CPU total {ms(tot, secs):.0f} ms por quadro (a {FPS} fps)")
        for tid, w in by.most_common(30):
            print(f"  {ms(w, secs):6.1f} ms/quadro  {tid:6} {names.get(tid, '')}")
        return
    which = cmd[1] if cmd[0] == "top" else (cmd[2] if len(cmd) > 2 else None)
    group = pick(samples, names, which)
    if cmd[0] == "top":
        n = int(cmd[2]) if len(cmd) > 2 else 50
        inc, exc = collections.Counter(), collections.Counter()
        for s in group:
            fr = frames_named(mods, s)
            exc[fr[0] + "  " + line(s[2][0], False)] += s[1]
            for f in set(fr):
                inc[f] += s[1]
        print("-- inclusivo, ms/quadro")
        for f, w in inc.most_common(n):
            print(f"  {ms(w, secs):6.2f}  {f[:200]}")
        print("-- exclusivo, ms/quadro")
        for f, w in exc.most_common(n // 2):
            print(f"  {ms(w, secs):6.2f}  {f[:200]}")
    elif cmd[0] in ("callers", "callees"):
        sub = cmd[1]
        chains = collections.Counter()
        total = 0
        for s in group:
            fr = frames_named(mods, s)
            idx = next((i for i, f in enumerate(fr) if sub in f), None)
            if idx is None:
                continue
            total += s[1]
            if cmd[0] == "callers":
                ch = [f"{fr[j]} [{line(s[2][j], True)}]" for j in range(idx + 1, min(idx + 6, len(fr)))]
            else:
                ch = [f"{fr[j]} [{line(s[2][j], j > 0)}]" for j in range(idx - 1, max(idx - 4, -1), -1)]
            chains[" <- ".join(ch) if cmd[0] == "callers" else " -> ".join(ch) or "(ela mesma)"] += s[1]
        print(f"{sub}: {ms(total, secs):.2f} ms/quadro")
        for c, w in chains.most_common(20):
            print(f"  {ms(w, secs):6.2f}  {c[:400]}")


main()
