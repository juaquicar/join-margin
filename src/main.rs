use clap::Parser;
use join_margin::audit;
use std::{fs, io, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// GeoJSON FeatureCollection of Point features.
    #[arg(long)]
    points: PathBuf,
    /// GeoJSON FeatureCollection of Polygon or MultiPolygon features.
    #[arg(long)]
    zones: PathBuf,
    /// Default uncertainty radius in metres. A point's radius_m property overrides it.
    #[arg(long, default_value_t = 10.0)]
    radius: f64,
    /// Write a GeoJSON witness layer alongside the JSON report on stdout.
    #[arg(long)]
    witnesses: Option<PathBuf>,
    /// Return exit code 2 if this many sensitive points are exceeded.
    #[arg(long)]
    max_sensitive: Option<usize>,
}

fn run(args: Args) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let report = audit(
        &fs::read_to_string(&args.points).map_err(|e| format!("{}: {e}", args.points.display()))?,
        &fs::read_to_string(&args.zones).map_err(|e| format!("{}: {e}", args.zones.display()))?,
        args.radius,
    )?;
    if let Some(path) = args.witnesses {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|file| {
                serde_json::to_writer_pretty(file, &report.witness_geojson())
                    .map_err(io::Error::other)
            })
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    use std::io::Write;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &report)?;
    writeln!(stdout)?;
    if let Some(limit) = args
        .max_sensitive
        .filter(|limit| report.sensitive_count > *limit)
    {
        eprintln!(
            "{} sensitive points exceed the allowed maximum of {limit}",
            report.sensitive_count
        );
        return Ok(ExitCode::from(2));
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("join-margin: {error}");
            ExitCode::FAILURE
        }
    }
}
