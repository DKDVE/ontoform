//! The `ontoform` command-line tool.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

include!("modules.rs");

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
    Check(cli::check::CheckArgs),
    /// Show what changed between two ontology files, in business terms. Exit 0 when nothing
    /// changed, 1 when something did, 2 on an error. Never calls an LLM or the network.
    Diff(cli::diff::DiffArgs),
    /// Write the ontology as RDF/OWL and its R2RML mapping, both in Turtle, into --out-dir.
    /// Takes no DDL; never calls an LLM or the network.
    Export(cli::export::ExportArgs),
    /// Measure agent accuracy on the ACME Insurance benchmark (needs the `eval` feature).
    Eval(cli::eval::EvalArgs),
    /// Draft a fresh ontology.toml from a DDL through an LLM pipeline (needs the `extract`
    /// feature, on by default). Every model call goes through the --cache file.
    Extract(cli::extract::ExtractArgs),
    /// Serve an ontology to MCP clients over stdio (needs the `mcp` feature). Reads the file
    /// once at start; never queries a database or calls an LLM.
    Serve(cli::serve::ServeArgs),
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
        Command::Check(args) => cli::check::run(&args),
        Command::Diff(args) => cli::diff::run(&args),
        Command::Export(args) => cli::export::run(&args),
        Command::Eval(args) => cli::eval::run(args).map(|()| 0),
        Command::Extract(args) => cli::extract::run(args).map(|()| 0),
        Command::Serve(args) => cli::serve::run(args),
    }
}

/// The exit code for `error`: 2 for an input `check` cannot read and for any error of `diff`,
/// the harness's own code when it has one, else 1.
fn exit_code(error: &anyhow::Error) -> u8 {
    if error.downcast_ref::<crate::check::CheckError>().is_some()
        || error.downcast_ref::<crate::diff::DiffError>().is_some()
    {
        return 2;
    }
    #[cfg(feature = "eval")]
    if let Some(bench) = error.downcast_ref::<crate::bench::BenchError>() {
        return u8::try_from(bench.exit_code()).unwrap_or(1);
    }
    #[cfg(feature = "extract")]
    if let Some(extract) = error.downcast_ref::<crate::extract::ExtractError>() {
        return u8::try_from(extract.exit_code()).unwrap_or(1);
    }
    let _ = error;
    1
}

/// The subcommands' flags and runners, one module per subcommand.
mod cli {
    /// `ontoform check` (spec 01).
    pub mod check {
        use std::io::Write;
        use std::path::PathBuf;

        use crate::check::{check, exit_code, load, render_human, render_json};
        use anyhow::Context;
        use clap::{Args, ValueEnum};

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

    /// `ontoform diff` (spec 06). In every build: it has no Cargo feature.
    pub mod diff {
        use std::io::Write;
        use std::path::{Path, PathBuf};

        use crate::check::load_ontology;
        use crate::diff::{diff_labelled, render_json, render_markdown, render_text, DiffError};
        use crate::ontology::{Ontology, Parsed};
        use clap::{Args, ValueEnum};

        /// How the changes are printed.
        #[derive(Debug, Clone, Copy, ValueEnum)]
        pub enum Format {
            /// One line per change, with indented lines for changed fields.
            Text,
            /// A Markdown list, as posted on a pull request.
            Markdown,
            /// JSON Lines: one object per change (docs/diff.schema.json).
            Json,
        }

        /// Flags of `ontoform diff`.
        #[derive(Debug, Args)]
        pub struct DiffArgs {
            /// The old ontology file, such as the pull request's base version.
            old: PathBuf,
            /// The new ontology file.
            new: PathBuf,
            /// The output format.
            #[arg(long, value_enum, default_value_t = Format::Text)]
            format: Format,
        }

        /// Compares the two files, prints notes on stderr and the changes on stdout, and returns 1
        /// when there is a change, else 0. Every error exits 2 (AC4): unreadable or unparseable
        /// files are a `CheckError`, the rest a `DiffError`.
        pub fn run(args: &DiffArgs) -> anyhow::Result<u8> {
            let old = load(&args.old)?;
            let new = load(&args.new)?;
            let (old_label, new_label) = (
                args.old.display().to_string(),
                args.new.display().to_string(),
            );
            let diff = match diff_labelled(&old, &old_label, &new, &new_label) {
                Ok(diff) => diff,
                Err(DiffError::Invalid(errors)) => {
                    // One `error:` line per problem; stdout stays empty.
                    let text: String = errors.iter().map(|e| format!("error: {e}\n")).collect();
                    write_all(&mut std::io::stderr().lock(), &text)?;
                    return Ok(2);
                }
                Err(other) => return Err(other.into()),
            };
            let notes: String = diff.notes.iter().map(|n| format!("note: {n}\n")).collect();
            write_all(&mut std::io::stderr().lock(), &notes)?;
            let text = match args.format {
                Format::Text => render_text(&diff),
                Format::Markdown => render_markdown(&diff),
                Format::Json => render_json(&diff),
            };
            write_all(&mut std::io::stdout().lock(), &text)?;
            Ok(u8::from(!diff.changes.is_empty()))
        }

        /// Reads one file; a format other than 1 counts as failing to parse (P6, AC4).
        fn load(file: &Path) -> anyhow::Result<Ontology> {
            let (_, parsed) = load_ontology(file)?;
            match parsed {
                Parsed::Supported(ontology) => Ok(ontology),
                Parsed::Unsupported { found, .. } => Err(DiffError::Unsupported {
                    file: file.display().to_string(),
                    found,
                }
                .into()),
            }
        }

        /// Writes and flushes `text`; a failure is a `DiffError` (exit 2, not 1).
        fn write_all(out: &mut dyn Write, text: &str) -> Result<(), DiffError> {
            out.write_all(text.as_bytes())?;
            out.flush()?;
            Ok(())
        }
    }

    /// `ontoform export` (spec 05). In every build: it has no Cargo feature.
    pub mod export {
        use std::io::Write;
        use std::path::PathBuf;

        use crate::check::{check_without_schema, exit_code, load_ontology, render_human};
        use crate::export::{render, write};
        use crate::ontology::Parsed;
        use anyhow::Context;
        use clap::Args;

        /// Flags of `ontoform export`.
        #[derive(Debug, Args)]
        pub struct ExportArgs {
            /// The ontology file.
            #[arg(default_value = "ontology.toml")]
            ontology: PathBuf,
            /// The directory `ontology.ttl` and `mapping.r2rml.ttl` are written to.
            #[arg(long, default_value = "export")]
            out_dir: PathBuf,
            /// Exit with code 1 on any warning, writing nothing.
            #[arg(long)]
            deny_warnings: bool,
        }

        /// Checks the ontology without a DDL, prints every diagnostic on stderr, and writes both
        /// documents unless the diagnostics fail (exit code 1, AC7). Nothing goes to stdout
        /// (05.11). Unreadable input is a `CheckError` (exit code 2); an `ExportError` exits 1.
        pub fn run(args: &ExportArgs) -> anyhow::Result<u8> {
            let (_, parsed) = load_ontology(&args.ontology)?;
            let diagnostics = check_without_schema(&parsed);
            let file = args.ontology.display().to_string();
            let mut stderr = std::io::stderr().lock();
            stderr
                .write_all(render_human(&file, &diagnostics).as_bytes())
                .and_then(|()| stderr.flush())
                .context("writing the diagnostics")?;
            drop(stderr);
            let code = exit_code(&diagnostics, args.deny_warnings);
            if code != 0 {
                return Ok(code);
            }
            // An unsupported format is an error diagnostic, so only a format-1 file gets here.
            let Parsed::Supported(ontology) = parsed else {
                anyhow::bail!("{file}: the format of this file is not supported");
            };
            let documents = render(&ontology)?;
            write(&documents, &args.out_dir)?;
            Ok(0)
        }
    }

    /// `extract` in a build without the `extract` feature: refuses with a message.
    #[cfg(not(feature = "extract"))]
    pub mod extract {
        use clap::Args;

        /// Any flags; this build cannot run `extract`.
        #[derive(Debug, Args)]
        pub struct ExtractArgs {
            /// Ignored.
            #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
            rest: Vec<String>,
        }

        /// Refuses: `extract` is not built in.
        pub fn run(args: ExtractArgs) -> anyhow::Result<()> {
            let _ = args.rest;
            anyhow::bail!(
                "this ontoform was built without the `extract` feature; rebuild with --features extract"
            )
        }
    }

    #[cfg(feature = "extract")]
    pub mod extract {
        use std::path::PathBuf;
        use std::time::Instant;

        use crate::extract::{
            extract_to_file, ExtractConfig, ReplayOnly, DEFAULT_CONTEXT_LIMIT,
            DEFAULT_SAMPLE_THRESHOLD,
        };
        use anyhow::Context;
        use clap::Args;
        use dag_agent::engine::NodeExecutor;
        use dag_agent::nodes::RigNodeExecutor;

        /// Flags of `ontoform extract`.
        #[derive(Debug, Args)]
        pub struct ExtractArgs {
            /// The database's DDL.
            #[arg(long)]
            ddl: PathBuf,
            /// The exact model, `openai:<exact-version>`; part of every cache key.
            #[arg(long)]
            model: String,
            /// The cache file every model call goes through. Without --record it must exist.
            #[arg(long)]
            cache: PathBuf,
            /// A Markdown or text documentation file; may be repeated.
            #[arg(long)]
            docs: Vec<PathBuf>,
            /// Send the distinct values of low-cardinality text columns, read from the CSV files
            /// in this directory, to the model. Off by default: it sends data to the LLM.
            #[arg(long, value_name = "DIR")]
            sample_values: Option<PathBuf>,
            /// Sample only columns with fewer distinct non-empty values than this.
            #[arg(long, value_name = "N", default_value_t = DEFAULT_SAMPLE_THRESHOLD)]
            sample_threshold: usize,
            /// The draft to write.
            #[arg(long, default_value = "ontology.toml")]
            output: PathBuf,
            /// Overwrite an existing output file with a fresh draft.
            #[arg(long)]
            force: bool,
            /// Allow live model calls on a cache miss. Without it nothing calls a provider.
            #[arg(long)]
            record: bool,
            /// Accept an alias model name such as openai:auto.
            #[arg(long)]
            allow_alias: bool,
            /// Context limit per node in bytes.
            #[arg(long, value_name = "BYTES", default_value_t = DEFAULT_CONTEXT_LIMIT)]
            context_limit: usize,
        }

        /// Runs `ontoform extract`.
        pub fn run(args: ExtractArgs) -> anyhow::Result<()> {
            let config = ExtractConfig {
                ddl: args.ddl,
                docs: args.docs,
                sample_values: args.sample_values,
                sample_threshold: args.sample_threshold,
                model: args.model,
                allow_alias: args.allow_alias,
                cache: args.cache,
                record: args.record,
                context_limit: args.context_limit,
                output: args.output,
                force: args.force,
            };
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("starting the async runtime")?;
            // Built only with --record: a replay never reads the provider's environment.
            let inner: Box<dyn NodeExecutor> = if config.record {
                Box::new(RigNodeExecutor::new())
            } else {
                Box::new(ReplayOnly)
            };
            let start = Instant::now();
            let extraction = runtime.block_on(extract_to_file(&config, inner))?;
            let seconds = start.elapsed().as_secs();
            if let Some(dir) = &config.sample_values {
                for table in &extraction.missing_tables {
                    eprintln!("note: no CSV for table {table} in {}", dir.display());
                }
            }
            for table in &extraction.tables_without_key {
                eprintln!(
                    "note: table {table} has no primary key; its concept was written without a key \
                     and needs one chosen by hand"
                );
            }
            for attribute in &extraction.dropped_values {
                if config.sample_values.is_some() {
                    eprintln!("note: dropped values of {attribute} whose codes were not sampled");
                } else {
                    eprintln!("note: dropped values of {attribute}: --sample-values was not given");
                }
            }
            eprintln!(
                "extract: {} model calls, {} live, {seconds} s",
                extraction.calls.len(),
                extraction.live_calls
            );
            Ok(())
        }
    }

    /// `serve` in a build without the `mcp` feature: refuses with a message.
    #[cfg(not(feature = "mcp"))]
    pub mod serve {
        use clap::Args;

        /// Any flags; this build cannot run `serve`.
        #[derive(Debug, Args)]
        pub struct ServeArgs {
            /// Ignored.
            #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
            rest: Vec<String>,
        }

        /// Refuses: `serve` is not built in.
        pub fn run(args: ServeArgs) -> anyhow::Result<u8> {
            let _ = args.rest;
            anyhow::bail!(
                "this ontoform was built without the `mcp` feature; rebuild with --features mcp"
            )
        }
    }

    /// `ontoform serve` (spec 04).
    #[cfg(feature = "mcp")]
    pub mod serve {
        use std::io::Write;
        use std::path::PathBuf;
        use std::sync::Arc;

        use crate::check::{check_without_schema, exit_code, load_ontology, render_human};
        use crate::ontology::Parsed;
        use crate::serve::{serve_stdio, Index};
        use anyhow::Context;
        use clap::Args;

        /// Flags of `ontoform serve`.
        #[derive(Debug, Args)]
        pub struct ServeArgs {
            /// The ontology file.
            #[arg(default_value = "ontology.toml")]
            ontology: PathBuf,
        }

        /// Checks the ontology without a DDL, prints every diagnostic on stderr, and serves it
        /// unless one is an error (exit code 1). Unreadable input is a `CheckError` (exit code 2).
        pub fn run(args: ServeArgs) -> anyhow::Result<u8> {
            let (source, parsed) = load_ontology(&args.ontology)?;
            let diagnostics = check_without_schema(&parsed);
            let file = args.ontology.display().to_string();
            let mut stderr = std::io::stderr().lock();
            stderr
                .write_all(render_human(&file, &diagnostics).as_bytes())
                .and_then(|()| stderr.flush())
                .context("writing the diagnostics")?;
            drop(stderr);
            if exit_code(&diagnostics, false) != 0 {
                return Ok(1);
            }
            // An unsupported format is an error diagnostic, so only a format-1 file gets here.
            let Parsed::Supported(ontology) = parsed else {
                return Ok(1);
            };
            let file_name = args
                .ontology
                .file_name()
                .map_or(file, |n| n.to_string_lossy().into_owned());
            let index = Arc::new(Index::new(ontology, source, file_name));
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("starting the async runtime")?;
            runtime.block_on(serve_stdio(index))?;
            Ok(0)
        }
    }

    /// `eval` in a build without the `eval` feature: refuses with a message.
    #[cfg(not(feature = "eval"))]
    pub mod eval {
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
    pub mod eval {
        use std::path::PathBuf;

        use crate::bench::{
            render_eval_json, render_eval_markdown, render_report, run_eval, Arm, EvalConfig,
            ReplayOnly, Slot, DEFAULT_CONTEXT_LIMIT,
        };
        use anyhow::Context;
        use clap::{Args, ValueEnum};
        use dag_agent::engine::NodeExecutor;
        use dag_agent::nodes::RigNodeExecutor;

        /// The arms `eval` can run (spec 03).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
        pub enum ArmArg {
            /// The 13-table DDL only.
            Schema,
            /// The committed draft `bench/generated/acme-ontology.toml`, without its header.
            Generated,
            /// The benchmark's reference ontology and its R2RML mapping.
            Reference,
        }

        impl ArmArg {
            fn arm(self) -> Arm {
                match self {
                    Self::Schema => Arm::Schema,
                    Self::Generated => Arm::Generated,
                    Self::Reference => Arm::Reference,
                }
            }
        }

        /// The report's format (03.4).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
        pub enum Format {
            /// The Markdown report.
            Markdown,
            /// The comparison report as JSON.
            Json,
        }

        /// Flags of `ontoform eval`.
        #[derive(Debug, Args)]
        pub struct EvalArgs {
            /// The arm to run; all three when absent. `--arm schema` alone prints item 00's report.
            #[arg(long, value_enum)]
            arm: Option<ArmArg>,
            /// The report's format; `json` is always the comparison report.
            #[arg(long, value_enum, default_value_t = Format::Markdown)]
            format: Format,
            /// Allow live model calls on a cache miss. Without it nothing calls a provider.
            #[arg(long)]
            record: bool,
            /// The exact model, `openai:<exact-version>`; required with --record when no arm has
            /// been recorded yet, else taken from the recorded arm's run.toml.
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
            let arms = match args.arm {
                Some(arm) => vec![arm.arm()],
                None => Arm::ALL.to_vec(),
            };
            if args.runs == Some(0) {
                return Err(
                    crate::bench::BenchError::Config("--runs must be at least 1".into()).into(),
                );
            }
            let mut config = EvalConfig::new(arms, args.bench_dir);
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
            let result = runtime.block_on(run_eval(&config, &factory))?;
            // Plan decision D5: only `--arm schema` in Markdown prints item 00's per-arm report.
            let text = match (args.arm, args.format, result.arms.as_slice()) {
                (Some(ArmArg::Schema), Format::Markdown, [schema]) => render_report(schema),
                (_, Format::Markdown, _) => render_eval_markdown(&result),
                (_, Format::Json, _) => render_eval_json(&result),
            };
            print!("{text}");
            Ok(())
        }
    }
}
