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
    /// Measure agent accuracy on the ACME Insurance benchmark (needs the `eval` feature).
    Eval(eval::EvalArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(exit_code(&error))
        }
    }
}

/// Runs the command.
fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::Eval(args) => eval::run(args),
    }
}

/// The exit code for `error`: the harness's own code when it has one, else 1.
fn exit_code(error: &anyhow::Error) -> u8 {
    #[cfg(feature = "eval")]
    if let Some(bench) = error.downcast_ref::<ontoform::bench::BenchError>() {
        return u8::try_from(bench.exit_code()).unwrap_or(1);
    }
    let _ = error;
    1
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
