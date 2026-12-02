mod run;
mod telemetry;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use std::{path::PathBuf, process::ExitCode};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Unimplemented {
    Trap,
    Zero,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Console {
    SeriesX,
    SeriesS,
}

#[derive(Parser)]
#[command(about = "Prepara ou inicia um executável Xbox x64 com a camada VIctory")]
struct Args {
    executable: PathBuf,
    #[arg(long)]
    execute: bool,
    #[arg(long)]
    strict: bool,
    #[arg(long)]
    memoria: bool,
    #[arg(long, value_enum, default_value = "series-s")]
    console: Console,
    #[arg(long, value_enum, default_value = "trap")]
    unimplemented: Unimplemented,
}

fn main() -> Result<ExitCode> {
    let args = Args::parse();
    victory_core::logging::init("info");
    let _monitor = args.memoria.then(telemetry::Monitor::start);
    let code = run::run(
        &args.executable,
        args.unimplemented,
        args.strict,
        args.execute,
        args.console,
    )?;
    Ok(if code == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
