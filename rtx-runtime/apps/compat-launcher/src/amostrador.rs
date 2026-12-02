//! CPU sampling profiler for one process, without administrator rights:
//! `VICTORY_AMOSTRAS=<start s>,<seconds>,<report file>`. A thread wakes about
//! every millisecond, suspends each thread of ours that used the CPU since the
//! last look, walks its stack with the unwind tables, resumes it, and weighs
//! the sample by the CPU cycles that thread used. At the end the addresses are
//! named through the program's PDB and a report is written.
//!
//! Nothing is allocated while a thread is suspended (it may hold the heap's
//! lock). Diagnostics only: off unless the variable is set.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    CONTEXT, GetThreadContext, IMAGEHLP_LINEW64, RtlLookupFunctionEntry, RtlVirtualUnwind,
    SYMBOL_INFOW, SymFromAddrW, SymGetLineFromAddrW64, SymInitializeW, SymSetOptions,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription, OpenThread,
    ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION,
    THREAD_SUSPEND_RESUME,
};

const DEPTH: usize = 48;
const CONTEXT_FULL: u32 = 0x0010_000B;

struct Sample {
    tid: u32,
    weight: u64,
    depth: u8,
    frames: [u64; DEPTH],
}

struct Watched {
    tid: u32,
    handle: HANDLE,
    cycles: u64,
}

pub fn start_from_env() {
    let Ok(spec) = std::env::var("VICTORY_AMOSTRAS") else { return };
    let parts: Vec<&str> = spec.splitn(3, ',').collect();
    let (Some(Ok(start)), Some(Ok(secs)), Some(out)) =
        (parts.first().map(|s| s.trim().parse::<f64>()), parts.get(1).map(|s| s.trim().parse::<f64>()), parts.get(2))
    else {
        eprintln!("VICTORY_AMOSTRAS=<início s>,<segundos>,<arquivo>: não entendido: {spec}");
        return;
    };
    let out = out.trim().to_owned();
    let _ = std::thread::Builder::new().name("amostrador".into()).spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(start));
        let samples = collect(Duration::from_secs_f64(secs));
        let _ = std::fs::write(format!("{out}.pilhas"), raw(&samples, secs));
        let report = report(&samples, secs);
        match std::fs::write(&out, report) {
            Ok(()) => eprintln!("amostrador: {} amostras em {out}", samples.len()),
            Err(e) => eprintln!("amostrador: {out}: {e}"),
        }
    });
}

fn threads(me: u32, known: &mut Vec<Watched>) {
    // SAFETY: plain Win32 calls; handles are closed when the thread is gone.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap.is_null() || snap as isize == -1 {
            return;
        }
        let pid = GetCurrentProcessId();
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut alive = Vec::new();
        let mut ok = Thread32First(snap, &mut entry) != 0;
        while ok {
            if entry.th32OwnerProcessID == pid && entry.th32ThreadID != me {
                alive.push(entry.th32ThreadID);
            }
            ok = Thread32Next(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        known.retain(|w| {
            let keep = alive.contains(&w.tid);
            if !keep {
                CloseHandle(w.handle);
            }
            keep
        });
        for tid in alive {
            if known.iter().any(|w| w.tid == tid) {
                continue;
            }
            let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, tid);
            if h.is_null() {
                continue;
            }
            let mut cycles = 0;
            QueryThreadCycleTime(h, &mut cycles);
            known.push(Watched { tid, handle: h, cycles });
        }
    }
}

/// The stack of a suspended thread, from its context. Allocates nothing.
fn walk(ctx: &mut CONTEXT, frames: &mut [u64; DEPTH]) -> usize {
    let mut n = 0;
    // SAFETY: the thread is suspended; unwinding reads its stack, which stays
    // mapped. A frame without unwind data is taken as a leaf whose return
    // address is at the stack pointer.
    unsafe {
        while n < DEPTH {
            let pc = ctx.Rip;
            if pc < 0x10000 {
                break;
            }
            frames[n] = pc;
            n += 1;
            let mut base = 0u64;
            let f = RtlLookupFunctionEntry(pc, &mut base, std::ptr::null_mut());
            if f.is_null() {
                if ctx.Rsp == 0 || ctx.Rsp % 8 != 0 {
                    break;
                }
                ctx.Rip = *(ctx.Rsp as *const u64);
                ctx.Rsp += 8;
            } else {
                let mut data = std::ptr::null_mut();
                let mut frame = 0u64;
                RtlVirtualUnwind(0, base, pc, f, ctx, &mut data, &mut frame, std::ptr::null_mut());
            }
        }
    }
    n
}

static TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn collect(span: Duration) -> Vec<Sample> {
    // SAFETY: GetCurrentThreadId has no preconditions.
    let me = unsafe { GetCurrentThreadId() };
    let mut known = Vec::new();
    let mut samples: Vec<Sample> = Vec::with_capacity(400_000);
    let began = Instant::now();
    let mut listed = Instant::now() - Duration::from_secs(1);
    let mut frames = [0u64; DEPTH];
    while began.elapsed() < span && samples.len() + 512 < samples.capacity() {
        if listed.elapsed() >= Duration::from_millis(250) {
            threads(me, &mut known);
            listed = Instant::now();
        }
        for w in &mut known {
            let mut now = 0u64;
            // SAFETY: a handle opened with query rights.
            unsafe { QueryThreadCycleTime(w.handle, &mut now) };
            let used = now.saturating_sub(w.cycles);
            w.cycles = now;
            // Under ~20 µs of CPU since the last look: idle, not worth a stop.
            if used < 50_000 {
                continue;
            }
            // SAFETY: suspended and resumed in pairs; nothing allocated between.
            let depth = unsafe {
                if SuspendThread(w.handle) == u32::MAX {
                    continue;
                }
                let mut ctx: CONTEXT = std::mem::zeroed();
                ctx.ContextFlags = CONTEXT_FULL;
                let depth = if GetThreadContext(w.handle, &mut ctx) != 0 { walk(&mut ctx, &mut frames) } else { 0 };
                ResumeThread(w.handle);
                depth
            };
            if depth > 0 {
                samples.push(Sample { tid: w.tid, weight: used, depth: depth as u8, frames });
            }
        }
        TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(1));
    }
    for w in known {
        // SAFETY: opened above.
        unsafe { CloseHandle(w.handle) };
    }
    samples
}

/// Every sample, for analysis elsewhere: the modules (base, name) seen, then
/// `tid weight addr...` a line.
fn raw(samples: &[Sample], secs: f64) -> String {
    let mut out = format!("S {secs} {}\n", TICKS.load(std::sync::atomic::Ordering::Relaxed));
    let mut bases: HashMap<u64, String> = HashMap::new();
    for s in samples {
        for &a in &s.frames[..s.depth as usize] {
            let (name, base) = Names::module(a);
            if base != 0 {
                bases.entry(base).or_insert(name);
            }
        }
    }
    for (b, n) in &bases {
        let _ = writeln!(out, "M {b:x} {n}");
    }
    for (tid, _) in samples.iter().map(|s| (s.tid, ())).collect::<HashMap<_, _>>() {
        let _ = writeln!(out, "T {tid} {}", thread_name(tid));
    }
    for s in samples {
        let _ = write!(out, "{} {}", s.tid, s.weight);
        for &a in &s.frames[..s.depth as usize] {
            let _ = write!(out, " {a:x}");
        }
        out.push(char::from(10));
    }
    out
}

struct Names {
    cache: HashMap<u64, String>,
}

impl Names {
    fn new() -> Self {
        // SAFETY: dbghelp set up once, for this process.
        unsafe {
            SymSetOptions(0x2 | 0x4 | 0x10); // undecorate, deferred loads, line numbers
            SymInitializeW(GetCurrentProcess(), std::ptr::null(), 1);
        }
        Names { cache: HashMap::new() }
    }

    fn module(addr: u64) -> (String, u64) {
        // SAFETY: a lookup that takes no reference.
        unsafe {
            let mut h = std::ptr::null_mut();
            if GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                addr as *const u16,
                &mut h,
            ) == 0
            {
                return ("?".into(), 0);
            }
            let mut buf = [0u16; 512];
            let n = GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) as usize;
            let path = String::from_utf16_lossy(&buf[..n]);
            let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
            (name, h as u64)
        }
    }

    fn name(&mut self, addr: u64) -> String {
        if let Some(n) = self.cache.get(&addr) {
            return n.clone();
        }
        let name = Self::lookup(addr);
        self.cache.insert(addr, name.clone());
        name
    }

    /// The function only (for grouping).
    fn lookup(addr: u64) -> String {
        #[repr(C)]
        struct Buf {
            info: SYMBOL_INFOW,
            more: [u16; 1024],
        }
        // SAFETY: the buffer is as large as MaxNameLen says.
        unsafe {
            let mut b: Buf = std::mem::zeroed();
            b.info.SizeOfStruct = size_of::<SYMBOL_INFOW>() as u32;
            b.info.MaxNameLen = 1024;
            let mut disp = 0u64;
            if SymFromAddrW(GetCurrentProcess(), addr, &mut disp, &mut b.info) != 0 {
                let p = b.info.Name.as_ptr();
                let len = (b.info.NameLen as usize).min(1024);
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                return short(&name);
            }
        }
        let (module, base) = Self::module(addr);
        if base == 0 { format!("?{addr:#x}") } else { format!("{module}+{:#x}", addr - base) }
    }

    fn line(addr: u64) -> String {
        // SAFETY: as above.
        unsafe {
            let mut line: IMAGEHLP_LINEW64 = std::mem::zeroed();
            line.SizeOfStruct = size_of::<IMAGEHLP_LINEW64>() as u32;
            let mut disp = 0u32;
            if SymGetLineFromAddrW64(GetCurrentProcess(), addr, &mut disp, &mut line) != 0 && !line.FileName.is_null() {
                let mut n = 0;
                while *line.FileName.add(n) != 0 {
                    n += 1;
                }
                let file = String::from_utf16_lossy(std::slice::from_raw_parts(line.FileName, n));
                let short = file.rsplit(['\\', '/']).take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
                return format!("{short}:{}", line.LineNumber);
            }
        }
        String::new()
    }
}

/// Drops generic parameters and the hash, keeps `crate::path::fn`.
fn short(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn thread_name(tid: u32) -> String {
    // SAFETY: a handle opened for the query and closed.
    unsafe {
        let h = OpenThread(THREAD_QUERY_INFORMATION | 0x0800, 0, tid);
        if h.is_null() {
            return String::new();
        }
        let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
        let mut name = String::new();
        if GetThreadDescription(h, &mut p) >= 0 && !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            name = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            windows_sys::Win32::Foundation::LocalFree(p as _);
        }
        CloseHandle(h);
        name
    }
}

fn report(samples: &[Sample], secs: f64) -> String {
    let mut names = Names::new();
    let total: u64 = samples.iter().map(|s| s.weight).sum::<u64>().max(1);
    let mut by_thread: HashMap<u32, u64> = HashMap::new();
    for s in samples {
        *by_thread.entry(s.tid).or_default() += s.weight;
    }
    let mut threads: Vec<(u32, u64)> = by_thread.into_iter().collect();
    threads.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out = String::new();
    let _ = writeln!(out, "{} amostras em {secs:.0} s; ciclos de CPU por thread (todas = 100%):", samples.len());
    for (tid, w) in threads.iter().take(25) {
        let _ = writeln!(out, "  {:5.1}%  thread {tid} {}", *w as f64 * 100.0 / total as f64, thread_name(*tid));
    }
    // The busy threads one by one, then all threads together.
    let mut groups: Vec<(String, Vec<&Sample>)> = threads
        .iter()
        .take(4)
        .map(|(tid, _)| (format!("thread {tid} {}", thread_name(*tid)), samples.iter().filter(|s| s.tid == *tid).collect()))
        .collect();
    groups.push(("todas as threads".into(), samples.iter().collect()));
    for (title, group) in groups {
        let gt: u64 = group.iter().map(|s| s.weight).sum::<u64>().max(1);
        let mut incl: HashMap<String, u64> = HashMap::new();
        let mut excl: HashMap<String, u64> = HashMap::new();
        let mut leaf_line: HashMap<String, u64> = HashMap::new();
        for s in &group {
            let fr = &s.frames[..s.depth as usize];
            let mut seen: Vec<String> = Vec::with_capacity(fr.len());
            for (i, &a) in fr.iter().enumerate() {
                // A return address points after its call: one byte back names the call's line.
                let n = names.name(if i == 0 { a } else { a - 1 });
                if i == 0 {
                    *excl.entry(n.clone()).or_default() += s.weight;
                    let l = Names::line(a);
                    *leaf_line.entry(format!("{n}  {l}")).or_default() += s.weight;
                }
                if !seen.contains(&n) {
                    *incl.entry(n.clone()).or_default() += s.weight;
                    seen.push(n);
                }
            }
        }
        let pct = |w: u64| w as f64 * 100.0 / gt as f64;
        let _ = writeln!(out, "\n== {title}: {:.1}% de todo o CPU amostrado", gt as f64 * 100.0 / total as f64);
        let mut v: Vec<_> = incl.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let _ = writeln!(out, "-- inclusivo (a função e o que ela chama):");
        for (n, w) in v.iter().take(60) {
            let _ = writeln!(out, "  {:5.1}%  {n}", pct(*w));
        }
        let mut v: Vec<_> = excl.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let _ = writeln!(out, "-- exclusivo (onde a CPU estava):");
        for (n, w) in v.iter().take(30) {
            let _ = writeln!(out, "  {:5.1}%  {n}", pct(*w));
        }
        let mut v: Vec<_> = leaf_line.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        let _ = writeln!(out, "-- linhas mais quentes:");
        for (n, w) in v.iter().take(25) {
            let _ = writeln!(out, "  {:5.1}%  {n}", pct(*w));
        }
    }
    out
}
