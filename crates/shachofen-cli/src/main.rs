#![forbid(unsafe_code)]
use clap::{Args, Parser, Subcommand};
use shachofen_core::{DecodeOptions, EncodeOptions, Error, Stats, decode, encode};
use std::{
    cell::Cell,
    fs::File,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

const HELP: &str = "Format v0 provides no confidentiality or integrity.\nExamples:\n  shachofen encode data.bin data.pgn\n  shachofen decode data.pgn -\nExit codes: 0 success, 1 I/O, 2 usage, 3 invalid PGN or format, 4 illegal move.";
#[derive(Parser)]
#[command(name="shachofen",version=concat!(env!("CARGO_PKG_VERSION")," format v0 ",env!("REV")),propagate_version=true,after_help=HELP)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Count games, moves and recovered v0 payload bits without saving the payload.
    #[command(after_help=HELP)]
    Inspect { input: PathBuf },
    /// Convert bytes to chess games.
    #[command(after_help=HELP)]
    Encode(Paths),
    /// Recover bytes from chess games.
    #[command(after_help=HELP)]
    Decode {
        #[command(flatten)]
        paths: Paths,
        /// Reproduce Python bit padding and discard incomplete tails.
        #[arg(long)]
        strict_v0: bool,
    },
}
#[derive(Args)]
struct Paths {
    /// File to read, or - for stdin.
    input: PathBuf,
    /// Destination file, or - for stdout.
    output: PathBuf,
    /// Replace an existing output after successful conversion.
    #[arg(short, long)]
    force: bool,
    /// Suppress progress and stats.
    #[arg(short, long)]
    quiet: bool,
    /// Report game, move and byte counts on stderr.
    #[arg(long)]
    stats: bool,
    /// Only v0 is supported.
    #[arg(long, default_value = "v0")]
    format: String,
}
fn open_input(path: &std::path::Path) -> io::Result<Box<dyn Read>> {
    if path.as_os_str() == "-" {
        Ok(Box::new(io::stdin().lock()))
    } else {
        Ok(Box::new(File::open(path)?))
    }
}
fn run() -> Result<(), Error> {
    let (args, mode) = match Cli::parse().command {
        Action::Inspect { input } => {
            let stats = decode(open_input(&input)?, io::sink(), &DecodeOptions::default())?;
            writeln!(
                io::stdout().lock(),
                "games={} moves={} bits={} payload_bytes={}",
                stats.games,
                stats.moves,
                u128::from(stats.bytes_out) * 8,
                stats.bytes_out
            )?;
            return Ok(());
        }
        Action::Encode(p) => (p, None),
        Action::Decode { paths, strict_v0 } => (paths, Some(strict_v0)),
    };
    if args.format != "v0" {
        return Err(Error::Invalid("unsupported format (expected v0)"));
    }
    let input = open_input(&args.input)?;
    let last = Cell::new(Instant::now());
    let report = |s: &Stats| {
        if last.get().elapsed() > Duration::from_millis(300) {
            eprint!("\r{} games, {} moves", s.games, s.moves);
            last.set(Instant::now())
        }
    };
    let progress: shachofen_core::Callback = if !args.quiet && io::stderr().is_terminal() {
        Some(&report)
    } else {
        None
    };
    let convert = |out: &mut dyn Write| match mode {
        None => encode(
            input,
            out,
            &EncodeOptions {
                progress,
                ..Default::default()
            },
        ),
        Some(strict_v0) => decode(
            input,
            out,
            &DecodeOptions {
                progress,
                strict_v0,
                ..Default::default()
            },
        ),
    };
    let stats = if args.output.as_os_str() == "-" {
        convert(&mut io::stdout().lock())?
    } else {
        if !args.force && args.output.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "output exists, use --force to replace it",
            )
            .into());
        }
        let dir = args
            .output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        let mut tmp = NamedTempFile::new_in(dir)?;
        let stats = convert(tmp.as_file_mut())?;
        tmp.as_file().sync_all()?;
        if args.force {
            tmp.persist(&args.output)
        } else {
            tmp.persist_noclobber(&args.output)
        }
        .map_err(|e| e.error)?;
        stats
    };
    if progress.is_some() {
        eprintln!()
    }
    if args.stats && !args.quiet {
        eprintln!(
            "games={} moves={} bytes_in={} bytes_out={}",
            stats.games, stats.moves, stats.bytes_in, stats.bytes_out
        );
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("shachofen: {e}");
            ExitCode::from(match e {
                Error::Io(_) => 1,
                Error::Invalid(_) => 3,
                Error::Illegal(_) => 4,
            })
        }
    }
}
