//! `cargo xtask verify-rules`: the weekly rule verification (ADEV-1252).
//!
//! Runs astrid-rules' property tests (`crates/astrid-rules/tests/properties.rs`) at a high case count
//! and its Kani bounded proofs (`mod proofs` in `crates/astrid-rules/src/permissions/mod.rs`), then prints each property with
//! its case count and the seed that replays it.
//!
//! Exit codes, so a scheduler can tell three things apart:
//!
//! - `0`: everything ran and passed (or `--skip-kani` was asked for, and the report says so).
//! - `1`: a property or a proof failed. The seed to replay is in the report.
//! - `2`: something could not run — Kani is not installed, or the tests did not build. That is
//!   never a pass: the report says "COULD NOT RUN" and the exit code is non-zero.

use std::io::{BufRead, BufReader};
use std::process::{Command, ExitCode, Stdio};

const DEFAULT_CASES: u32 = 10_000;

struct Options {
    cases: u32,
    seed: u64,
    skip_kani: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        cases: DEFAULT_CASES,
        seed: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u64)
            .unwrap_or(1),
        skip_kani: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cases" => {
                options.cases = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .ok_or("--cases needs a number")?;
            }
            "--seed" => {
                options.seed = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .ok_or("--seed needs a number")?;
            }
            "--skip-kani" => options.skip_kani = true,
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(options)
}

/// What one tool did.
enum Outcome {
    Passed,
    Failed,
    CouldNotRun(String),
}

pub fn run(root: &std::path::Path, args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("verify-rules: {message}\n\nusage: cargo xtask verify-rules [--cases N] [--seed N] [--skip-kani]");
            return ExitCode::from(2);
        }
    };
    println!(
        "verify-rules: {} cases per property, seed {} (replay: cargo xtask verify-rules --seed {} --cases {})\n",
        options.cases, options.seed, options.seed, options.cases
    );

    let properties = run_properties(root, &options);
    let proofs = if options.skip_kani {
        None
    } else {
        Some(run_proofs(root))
    };

    println!("\n== verify-rules summary ==");
    report("property tests (proptest)", &properties);
    match &proofs {
        Some(outcome) => report("bounded proofs (Kani)", outcome),
        None => println!("  bounded proofs (Kani): NOT RUN (--skip-kani)"),
    }

    let outcomes = [Some(&properties), proofs.as_ref()];
    if outcomes
        .iter()
        .flatten()
        .any(|outcome| matches!(outcome, Outcome::Failed))
    {
        ExitCode::from(1)
    } else if outcomes
        .iter()
        .flatten()
        .any(|outcome| matches!(outcome, Outcome::CouldNotRun(_)))
    {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

fn report(name: &str, outcome: &Outcome) {
    match outcome {
        Outcome::Passed => println!("  {name}: PASSED"),
        Outcome::Failed => println!("  {name}: FAILED"),
        Outcome::CouldNotRun(why) => println!("  {name}: COULD NOT RUN — {why}"),
    }
}

/// The property tests, in release (they run a lot of cases), one thread per core.
fn run_properties(root: &std::path::Path, options: &Options) -> Outcome {
    println!("== property tests ==");
    let spawned = Command::new("cargo")
        .current_dir(root)
        .args([
            "test",
            "-p",
            "astrid-rules",
            "--test",
            "properties",
            "--release",
            "--",
            "--nocapture",
        ])
        .env("PROPTEST_CASES", options.cases.to_string())
        .env("PROPTEST_RNG_SEED", options.seed.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return Outcome::CouldNotRun(format!("cargo did not start: {error}")),
    };

    let mut lines = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            // Each test prints its properties as `PROPERTY <name>: ...`, possibly after the
            // harness's own `test <name> ... ` prefix.
            if let Some(at) = line.find("PROPERTY ") {
                let property = line[at..].to_string();
                println!("  {property}");
                lines.push(property);
            }
        }
    }
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => return Outcome::CouldNotRun(format!("cargo did not finish: {error}")),
    };
    if lines.is_empty() {
        // The test binary did not build, or ran nothing. Neither is a pass.
        return Outcome::CouldNotRun("no property reported (did the tests build?)".into());
    }
    if status.success() && lines.iter().all(|line| line.contains(": ok,")) {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

/// The Kani proofs. `cargo kani` is a separate install (`cargo install --locked kani-verifier &&
/// cargo kani setup`); without it this says so rather than passing.
fn run_proofs(root: &std::path::Path) -> Outcome {
    println!("\n== bounded proofs ==");
    let available = Command::new("cargo")
        .args(["kani", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !available {
        return Outcome::CouldNotRun(
            "cargo-kani is not installed (cargo install --locked kani-verifier && cargo kani setup)"
                .into(),
        );
    }

    let spawned = Command::new("cargo")
        .current_dir(root)
        .args(["kani", "-p", "astrid-rules"])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return Outcome::CouldNotRun(format!("cargo kani did not start: {error}")),
    };
    let mut harness = String::new();
    let mut proved = 0usize;
    let mut failed = 0usize;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(name) = line.strip_prefix("Checking harness ") {
                harness = name.trim_end_matches("...").to_string();
            } else if line.starts_with("VERIFICATION:- SUCCESSFUL") {
                proved += 1;
                println!("  PROOF {harness}: verified");
            } else if line.starts_with("VERIFICATION:- FAILED") {
                failed += 1;
                println!("  PROOF {harness}: FAILED");
            }
        }
    }
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => return Outcome::CouldNotRun(format!("cargo kani did not finish: {error}")),
    };
    println!("  {proved} harnesses verified, {failed} failed");
    if failed > 0 {
        Outcome::Failed
    } else if status.success() && proved > 0 {
        Outcome::Passed
    } else {
        Outcome::CouldNotRun("cargo kani verified nothing (did it build?)".into())
    }
}
