use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

const MIB: f64 = 1024.0 * 1024.0;
#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx {
    size: u32,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    peak_paged_pool: usize,
    paged_pool: usize,
    peak_nonpaged_pool: usize,
    nonpaged_pool: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCountersEx,
        size: u32,
    ) -> i32;
}

fn memory() -> io::Result<ProcessMemoryCountersEx> {
    let size = std::mem::size_of::<ProcessMemoryCountersEx>() as u32;
    let mut counters = ProcessMemoryCountersEx {
        size,
        ..Default::default()
    };
    // The current-process pseudo-handle needs no close. The buffer matches
    // the Windows PROCESS_MEMORY_COUNTERS_EX layout and lives through the call.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(counters)
}

fn sample() {
    match memory() {
        Ok(s) => eprintln!(
            "memoria rss_mib={:.2} commit_privado_mib={:.2} pico_rss_mib={:.2}",
            s.working_set as f64 / MIB,
            s.private_usage as f64 / MIB,
            s.peak_working_set as f64 / MIB,
        ),
        Err(error) => eprintln!("memoria erro={error}"),
    }
    if let Some([(local, local_budget), (nonlocal, nonlocal_budget)]) = victory_gpu::video_memory()
    {
        eprintln!(
            "gpu local_mb={local:.2} orcamento_local_mb={local_budget:.2} nao_local_mb={nonlocal:.2} orcamento_nao_local_mb={nonlocal_budget:.2}"
        );
    }
}

pub struct Monitor {
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Monitor {
    pub fn start() -> Self {
        let (stop, signal) = mpsc::channel();
        sample();
        let worker = thread::spawn(move || {
            while signal.recv_timeout(Duration::from_secs(2)) == Err(RecvTimeoutError::Timeout) {
                sample();
            }
        });
        Self {
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        sample();
    }
}
