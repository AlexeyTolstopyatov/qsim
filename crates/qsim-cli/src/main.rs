use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use qsim_app::simulate_v1;

#[derive(Parser, Debug)]
#[command(
    name = "qsim",
    about = "v1 Circuits execution using SveX engine"
)]
struct Cli {
    /// File location
    #[arg(short, long)]
    input: PathBuf,

    #[arg(short, long)]
    shots: Option<u64>,

    /// Random integers generator fixup
    #[arg(long)]
    seed: Option<u64>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let input = match std::fs::read_to_string(&cli.input) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Unable to read {}: {err}", cli.input.display());
            return ExitCode::FAILURE;
        }
    };
    match simulate_v1(&input, cli.shots, cli.seed) {
        Ok(outcome) => {
            println!("Shots Executed: {}", outcome.shots);
            println!("Counters:");
            for (bits, count) in &outcome.counts.0 {
                println!("  {bits}: {count}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Exec Error: {err}");
            ExitCode::FAILURE
        }
    }
}
