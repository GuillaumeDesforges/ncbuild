mod build;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ncbuild")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build the project
    Build,
}

pub fn run() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Build => build::build_cwd(),
    }
}
