use object::{NameOrOrdinal, Object, ReadCache, pe::IMAGE_FILE_MACHINE_AMD64, read::pe::PeFile64};
use std::{
    collections::BTreeMap,
    error::Error,
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

pub fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let cache = ReadCache::new(File::open(path)?);
    let pe = PeFile64::parse(&cache)?;
    let mut libraries = BTreeMap::<String, Vec<String>>::new();
    for import in pe.imports()? {
        let import = import?;
        let name = match import.name() {
            NameOrOrdinal::Name(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            NameOrOrdinal::Ordinal(ordinal) => format!("#{ordinal}"),
        };
        libraries
            .entry(String::from_utf8_lossy(import.library()).to_ascii_lowercase())
            .or_default()
            .push(name);
    }
    let machine = pe
        .nt_headers()
        .file_header
        .machine
        .get(object::LittleEndian);
    let architecture = if machine == IMAGE_FILE_MACHINE_AMD64 {
        "x64"
    } else {
        "outro"
    };
    let count: usize = libraries.values().map(Vec::len).sum();
    let mut output = BufWriter::new(io::stdout().lock());
    writeln!(
        output,
        "arquitetura={architecture} dlls={} importacoes={count}",
        libraries.len()
    )?;
    for (library, mut symbols) in libraries {
        symbols.sort_unstable();
        writeln!(output, "\n{library} ({})", symbols.len())?;
        for symbol in symbols {
            writeln!(output, "  {symbol}")?;
        }
    }
    output.flush()?;
    Ok(())
}
