mod amostrador;
mod d3d12_core;
mod perfil;
mod run;
#[path = "../../victory/src/shader.rs"]
#[allow(dead_code)]
mod shader;
mod telemetry;
#[path = "../../victory/src/translate.rs"]
#[allow(dead_code)]
mod translate;
#[path = "../../victory/src/warm.rs"]
mod warm;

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
    /// Compila shaders e pipelines antes de jogar e sai (faça após cada versão nova).
    #[arg(long, conflicts_with = "execute")]
    preparar: bool,
    /// Com --preparar: todos os pipelines do jogo (horas), não só os já usados.
    #[arg(long, requires = "preparar")]
    tudo: bool,
    /// Desliga o perfil RTX (para comparar com o comportamento antigo).
    #[arg(long)]
    sem_perfil_rtx: bool,
    /// DLSS: off, dlaa, quality, balanced ou performance.
    #[arg(long, default_value = "quality", value_parser = ["off", "dlaa", "quality", "balanced", "performance"])]
    dlss: String,
    /// Geração de quadros DLSS 2x (RTX 40 ou mais nova; exige DLSS ligado).
    #[arg(long)]
    framegen: bool,
    /// Limite de quadros por segundo.
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u32).range(1..=1000))]
    fps: u32,
    #[arg(long, value_enum, default_value = "series-s")]
    console: Console,
    #[arg(long, value_enum, default_value = "trap")]
    unimplemented: Unimplemented,
}

/// Paths for the shared modules (they ask for the configured ones otherwise).
fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(!paths.is_empty(), "nenhum caminho informado");
    Ok(paths)
}

/// Translates every shader and makes the pipelines earlier runs wrote down, so
/// that play does not stall, or drop draws, while the driver compiles them.
fn preparar(executable: &std::path::Path, tudo: bool) -> Result<()> {
    let folder = executable.parent().map(PathBuf::from).unwrap_or_default();
    translate::precompile(vec![folder], None)?;
    warm::run(None, None, false, !tudo, None)?;
    warm::into_library(None)
}

fn main() -> Result<ExitCode> {
    d3d12_core::match_d3d12_core();
    // Before anything else can take the address space it needs.
    victory_hle::reserve_upload_space();
    // What `warm` starts this program again with, for its worker processes.
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if let [first, flag, list] = raw.as_slice()
        && first == "warm"
        && flag == "--these"
    {
        warm::run(None, None, false, false, Some(list.clone()))?;
        return Ok(ExitCode::SUCCESS);
    }
    let args = Args::parse();
    if !args.sem_perfil_rtx {
        let dlss = (args.dlss != "off").then_some(args.dlss.as_str());
        perfil::apply(dlss, matches!(args.console, Console::SeriesX), args.fps, args.framegen);
    }
    victory_core::logging::init("info");
    if args.preparar {
        preparar(&args.executable, args.tudo)?;
        return Ok(ExitCode::SUCCESS);
    }
    amostrador::start_from_env();
    let _monitor = args.memoria.then(telemetry::Monitor::start);
    run::run(
        &args.executable,
        args.unimplemented,
        args.strict,
        args.execute,
        args.console,
    )?;
    Ok(ExitCode::SUCCESS)
}
