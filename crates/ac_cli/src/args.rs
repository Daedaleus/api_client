//! The command line.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

/// Runs API requests of a collection, e.g. in CI.
#[derive(Debug, Parser)]
#[command(name = "api-client-cli", version, about)]
pub struct Args {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the requests of a collection one after another.
    Run(RunArgs),
    /// Run the flows of a collection: its tests over several requests.
    Flows(FlowsArgs),
}

/// Arguments of `run`.
#[derive(Debug, Clone, PartialEq, Eq, clap::Args)]
pub struct RunArgs {
    /// The collection folder.
    pub collection: PathBuf,
    /// Name of the environment to use.
    #[arg(short, long)]
    pub env: Option<String>,
    /// Only the folder or request at this path of names, e.g. `Auth/Login`.
    #[arg(long)]
    pub only: Option<String>,
    /// How to report.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// A status of 400 or more does not count as failed.
    #[arg(long)]
    pub allow_error_status: bool,
    /// A CSV or JSON file with variables, one row per iteration.
    #[arg(long)]
    pub data: Option<PathBuf>,
    /// How often to run the requests; by default once per data row.
    #[arg(short = 'n', long)]
    pub iterations: Option<u32>,
    /// Pause between two requests, in milliseconds.
    #[arg(long, default_value_t = 0)]
    pub delay: u64,
    /// Stop after the first request that failed.
    #[arg(long)]
    pub bail: bool,
}

/// Arguments of `flows`.
#[derive(Debug, Clone, PartialEq, Eq, clap::Args)]
pub struct FlowsArgs {
    /// The collection folder.
    pub collection: PathBuf,
    /// Name of the environment to use.
    #[arg(short, long)]
    pub env: Option<String>,
    /// Only the flow of this name, e.g. `order` for `flows/order.flow.ts`.
    #[arg(long)]
    pub only: Option<String>,
    /// Run a failing test again up to this often (0 to 10).
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..=10))]
    pub retries: u32,
    /// How to report.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}

/// Report formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// For people.
    Text,
    /// For programs.
    Json,
    /// `JUnit` XML, read by most CI systems.
    Junit,
}
