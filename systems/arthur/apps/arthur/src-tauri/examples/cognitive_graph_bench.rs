//! Offline score-only CLI. No credentials, models, database or network access.
#![cfg_attr(not(test), allow(dead_code))]
#[path = "../src/graph_v2/mod.rs"]
mod graph_v2;

use std::{env, fs, io, process::ExitCode};

use graph_v2::benchmark::{digest, load_corpus, score, validate_splits, Run};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.first().and_then(|arg| arg.to_str()) {
        Some("validate") if args.len() > 1 => {
            let mut corpora = Vec::new();
            let mut manifest = Vec::new();
            for path in &args[1..] {
                let bytes = fs::read(path)?;
                let corpus = load_corpus(&bytes)?;
                manifest.push(serde_json::json!({
                    "path": path.to_string_lossy(),
                    "version": corpus.version,
                    "split": corpus.split,
                    "sha256": digest(&bytes),
                    "projects": corpus.projects.len(),
                    "pairs": corpus.projects.iter().flat_map(|p| &p.checkpoints).map(|s| s.pairs.len()).sum::<usize>(),
                }));
                corpora.push(corpus);
            }
            validate_splits(&corpora)?;
            serde_json::to_writer_pretty(io::stdout().lock(), &manifest)?;
        }
        Some("score") if args.len() == 3 => {
            let bytes = fs::read(&args[1])?;
            let run: Run = serde_json::from_slice(&fs::read(&args[2])?)?;
            let report = score(&bytes, &run)?;
            serde_json::to_writer_pretty(io::stdout().lock(), &report)?;
        }
        _ => {
            return Err("usage: cognitive_graph_bench validate CORPUS... | score CORPUS RUN".into())
        }
    }
    println!();
    Ok(())
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
#[path = "../src/graph_v2/tests.rs"]
mod tests;
