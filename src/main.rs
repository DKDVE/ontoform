//! The `ontoform` command-line tool.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Ontology as code.
#[derive(Debug, Parser)]
#[command(name = "ontoform", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// The subcommands.
#[derive(Debug, Subcommand)]
enum Command {
    /// Validate an ontology against the DDL. Never calls an LLM or the network.
    Check(check::CheckArgs),
    /// Measure agent accuracy on the ACME Insurance benchmark (needs the `eval` feature).
    Eval(eval::EvalArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(exit_code(&error))
        }
    }
}

/// Runs the command and returns its exit code.
fn run(cli: Cli) -> anyhow::Result<u8> {
    match cli.command {
        Command::Check(args) => check::run(&args),
        Command::Eval(args) => eval::run(args).map(|()| 0),
    }
}

/// The exit code for `error`: 2 for an input `check` cannot read, the harness's own code when
/// it has one, else 1.
fn exit_code(error: &anyhow::Error) -> u8 {
    if error
        .downcast_ref::<ontoform::check::CheckError>()
        .is_some()
    {
        return 2;
    }
    #[cfg(feature = "eval")]
    if let Some(bench) = error.downcast_ref::<ontoform::bench::BenchError>() {
        return u8::try_from(bench.exit_code()).unwrap_or(1);
    }
    let _ = error;
    1
}

/// `ontoform check` (spec 01).
mod check {
    use std::io::Write;
    use std::path::PathBuf;

    use anyhow::Context;
    use clap::{Args, ValueEnum};
    use ontoform::check::{check, exit_code, load, render_human, render_json};

    /// How diagnostics are printed.
    #[derive(Debug, Clone, Copy, ValueEnum)]
    pub enum Format {
        /// One line per diagnostic: `<file>:<line>:<column>: error[<code>]: <message>`.
        Human,
        /// JSON Lines: one object per diagnostic.
        Json,
    }

    /// Flags of `ontoform check`.
    #[derive(Debug, Args)]
    pub struct CheckArgs {
        /// The ontology file.
        #[arg(default_value = "ontology.toml")]
        ontology: PathBuf,
        /// The database's DDL.
        #[arg(long)]
        ddl: PathBuf,
        /// Exit with code 1 on any warning.
        #[arg(long)]
        deny_warnings: bool,
        /// The output format.
        #[arg(long, value_enum, default_value_t = Format::Human)]
        format: Format,
    }

    /// Checks the ontology, prints the diagnostics on stdout and returns the exit code.
    /// Unreadable inputs are a `CheckError`, which `main` maps to exit code 2.
    pub fn run(args: &CheckArgs) -> anyhow::Result<u8> {
        let (parsed, schema) = load(&args.ontology, &args.ddl)?;
        let diagnostics = check(&parsed, &schema);
        let file = args.ontology.display().to_string();
        let text = match args.format {
            Format::Human => render_human(&file, &diagnostics),
            Format::Json => render_json(&file, &diagnostics),
        };
        let mut stdout = std::io::stdout().lock();
        stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush())
            .context("writing the diagnostics")?;
        Ok(exit_code(&diagnostics, args.deny_warnings))
    }
}

/// `eval` in a build without the `eval` feature: refuses with a message.
#[cfg(not(feature = "eval"))]
mod eval {
    use clap::Args;

    /// Any flags; this build cannot run the harness.
    #[derive(Debug, Args)]
    pub struct EvalArgs {
        /// Ignored.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        rest: Vec<String>,
    }

    /// Refuses: the harness is not built in.
    pub fn run(args: EvalArgs) -> anyhow::Result<()> {
        let _ = args.rest;
        anyhow::bail!(
            "this ontoform was built without the `eval` feature; rebuild with --features eval"
        )
    }
}

#[cfg(feature = "eval")]
mod eval {
    use std::path::PathBuf;

    use anyhow::Context;
    use clap::{Args, ValueEnum};
    use dag_agent::engine::NodeExecutor;
    use dag_agent::nodes::RigNodeExecutor;
    use ontoform::bench::{
        render_report, run_arm, Arm, ReplayOnly, RunConfig, Slot, DEFAULT_CONTEXT_LIMIT,
    };

    /// The arms `eval` can run. Item 03 adds the ontology arms.
    #[derive(Debug, Clone, Copy, ValueEnum)]
    pub enum ArmArg {
        /// The 13-table DDL only.
        Schema,
    }

    /// Flags of `ontoform eval`.
    #[derive(Debug, Args)]
    pub struct EvalArgs {
        /// The arm to run.
        #[arg(long, value_enum)]
        arm: ArmArg,
        /// Allow live model calls on a cache miss. Without it nothing calls a provider.
        #[arg(long)]
        record: bool,
        /// The exact model, `openai:<exact-version>`; required with --record.
        #[arg(long)]
        model: Option<String>,
        /// Runs per question (default 5; on replay from run.toml).
        #[arg(long)]
        runs: Option<u32>,
        /// Context limit per arm in bytes.
        #[arg(long, default_value_t = DEFAULT_CONTEXT_LIMIT)]
        context_limit: usize,
        /// SQLite instruction limit per model query (default 100,000,000; on replay from run.toml).
        #[arg(long)]
        query_instruction_limit: Option<u64>,
        /// The benchmark directory.
        #[arg(long, default_value = "bench")]
        bench_dir: PathBuf,
    }

    /// Runs `ontoform eval` and prints the report to stdout.
    pub fn run(args: EvalArgs) -> anyhow::Result<()> {
        let arm = match args.arm {
            ArmArg::Schema => Arm::Schema,
        };
        if args.runs == Some(0) {
            return Err(
                ontoform::bench::BenchError::Config("--runs must be at least 1".into()).into(),
            );
        }
        let mut config = RunConfig::new(arm, args.bench_dir);
        config.record = args.record;
        config.model = args.model;
        config.runs = args.runs;
        config.context_limit = args.context_limit;
        config.query_instruction_limit = args.query_instruction_limit;

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("starting the async runtime")?;
        // Built only with --record: a replay never reads the provider's environment.
        let live = config.record.then(RigNodeExecutor::new);
        let factory = move |slot: &Slot| -> Box<dyn NodeExecutor> {
            match &live {
                Some(live) => Box::new(live.clone()),
                None => Box::new(ReplayOnly::new(slot.clone())),
            }
        };
        let result = runtime.block_on(run_arm(&config, &factory))?;
        print!("{}", render_report(&result));
        Ok(())
    }
}
