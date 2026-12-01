mod subtitles;

use std::{
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand, ValueEnum};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check an SRT file or the SRT files directly inside a directory.
    Check { input: PathBuf },
    /// Shift every SRT timestamp by a signed number of milliseconds.
    Shift {
        input: PathBuf,
        #[arg(long, allow_hyphen_values = true)]
        offset_ms: i64,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Convert an SRT file to WebVTT.
    Convert {
        input: PathBuf,
        #[arg(long, value_enum)]
        to: Format,
        #[arg(short, long)]
        output: PathBuf,
    },
}

#[derive(Clone, ValueEnum)]
enum Format {
    Vtt,
}

fn read_srt(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    String::from_utf8(bytes)
        .map_err(|_| format!("{}: expected UTF-8 subtitle text", path.display()).into())
}

fn check_file(path: &Path) -> Result<()> {
    let input = read_srt(path)?;
    let cues = subtitles::parse_srt(&input).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut latest_end = 0;
    for cue in &cues {
        if cue.start < latest_end {
            eprintln!(
                "{}: warning: cue {} overlaps an earlier cue",
                path.display(),
                cue.id
            );
        }
        latest_end = latest_end.max(cue.end);
    }
    println!("{}: OK ({} cues)", path.display(), cues.len());
    Ok(())
}

fn check(input: &Path) -> Result<()> {
    let metadata = fs::metadata(input).map_err(|err| format!("{}: {err}", input.display()))?;
    if !metadata.is_dir() {
        if !metadata.is_file() {
            return Err(
                format!("{}: expected a regular file or directory", input.display()).into(),
            );
        }
        return check_file(input);
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(input).map_err(|err| format!("{}: {err}", input.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("srt"))
            && entry.file_type()?.is_file()
        {
            files.push(path);
        }
    }
    if files.is_empty() {
        return Err(format!("{}: no SRT files found", input.display()).into());
    }
    files.sort();
    let mut failed = 0;
    for path in &files {
        if let Err(err) = check_file(path) {
            eprintln!("{err}");
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} SRT files failed validation", files.len()).into());
    }
    Ok(())
}

fn write_new(path: &Path, contents: &str) -> Result<()> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = NamedTempFile::new_in(parent)
        .map_err(|err| format!("{}: create temporary output: {err}", path.display()))?;
    temporary
        .write_all(contents.as_bytes())
        .map_err(|err| format!("{}: write output: {err}", path.display()))?;
    temporary
        .persist_noclobber(path)
        .map_err(|err| format!("{}: save output: {}", path.display(), err.error))?;
    Ok(())
}

fn transform(
    input: &Path,
    output: &Path,
    render: impl FnOnce(&mut [subtitles::Cue<'_>]) -> Result<String>,
) -> Result<()> {
    let metadata = fs::metadata(input).map_err(|err| format!("{}: {err}", input.display()))?;
    if !metadata.is_file() {
        return Err(format!("{}: expected a regular SRT file", input.display()).into());
    }
    let contents = read_srt(input)?;
    let mut cues =
        subtitles::parse_srt(&contents).map_err(|err| format!("{}: {err}", input.display()))?;
    let rendered = render(&mut cues).map_err(|err| format!("{}: {err}", input.display()))?;
    write_new(output, &rendered)
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Check { input } => check(&input),
        Command::Shift {
            input,
            offset_ms,
            output,
        } => transform(&input, &output, |cues| {
            subtitles::shift(cues, offset_ms)?;
            Ok(subtitles::render_srt(cues))
        }),
        Command::Convert {
            input,
            to: Format::Vtt,
            output,
        } => transform(&input, &output, |cues| subtitles::render_vtt(cues)),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("mp3totext-subtitles: {err}");
            ExitCode::FAILURE
        }
    }
}
