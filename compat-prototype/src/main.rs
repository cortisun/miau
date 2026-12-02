mod gpu;
mod imports;
use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::MetadataExt,
    path::Path,
    process::ExitCode,
    time::Instant,
};

const MIB: usize = 1024 * 1024;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Default)]
struct Scan {
    files: u64,
    bytes: u64,
    checksum: u32,
}

impl Scan {
    fn read_file(&mut self, path: &Path, scratch: &mut [u8]) -> io::Result<()> {
        let mut file = File::open(path)?;
        loop {
            let count = file.read(scratch)?;
            if count == 0 {
                break;
            }
            self.bytes += count as u64;
            for &byte in &scratch[..count] {
                self.checksum = self.checksum.wrapping_add(u32::from(byte));
            }
        }
        self.files += 1;
        Ok(())
    }

    fn read_directory(&mut self, path: &Path, scratch: &mut [u8]) -> io::Result<()> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            if metadata.is_dir() {
                self.read_directory(&entry.path(), scratch)?;
            } else if metadata.is_file() {
                self.read_file(&entry.path(), scratch)?;
            }
        }
        Ok(())
    }
}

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

fn measure(label: &str) -> io::Result<()> {
    let sample = memory()?;
    println!(
        "{label} rss_mib={:.2} private_commit_mib={:.2} peak_rss_mib={:.2}",
        sample.working_set as f64 / MIB as f64,
        sample.private_usage as f64 / MIB as f64,
        sample.peak_working_set as f64 / MIB as f64,
    );
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--gpu" {
        return gpu::run();
    }
    if let [option, path] = args.as_slice() {
        if option == "--imports" {
            return imports::run(Path::new(path));
        }
    }
    let [path, cycles, buffer_mib] = args.as_slice() else {
        return Err("Uso: compat-prototype <arquivo-ou-pasta> <ciclos> <buffer-MiB>".into());
    };
    let cycles: u32 = cycles.to_string_lossy().parse()?;
    let buffer_mib: usize = buffer_mib.to_string_lossy().parse()?;
    if cycles == 0 || !(1..=256).contains(&buffer_mib) {
        return Err("Use pelo menos um ciclo e um buffer entre 1 e 256 MiB.".into());
    }

    let path = Path::new(path);
    let is_dir = fs::metadata(path)?.is_dir();
    measure("inicio")?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(buffer_mib * MIB)?;
    buffer.resize(buffer_mib * MIB, 0_u8);
    let mut scratch = buffer.into_boxed_slice();
    for cycle in 1..=cycles {
        let started = Instant::now();
        let mut scan = Scan::default();
        if is_dir {
            scan.read_directory(path, &mut scratch)?;
        } else {
            scan.read_file(path, &mut scratch)?;
        }
        println!(
            "ciclo={cycle} arquivos={} bytes={} checksum={:08x} ms={}",
            scan.files,
            scan.bytes,
            scan.checksum,
            started.elapsed().as_millis()
        );
        measure("apos_ciclo")?;
    }
    drop(scratch);
    measure("apos_liberar")?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
