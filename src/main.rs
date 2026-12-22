//! The `ontoform` command-line tool.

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
    #[cfg(feature = "eval")]
    Eval,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        #[cfg(feature = "eval")]
        Command::Eval => Ok(()),
    }
}
